package com.aymmora.player

import android.content.ComponentName
import android.content.Context
import android.net.Uri
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import androidx.annotation.OptIn
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
import androidx.media3.session.MediaController
import androidx.media3.session.SessionCommand
import androidx.media3.session.SessionError
import androidx.media3.session.SessionResult
import androidx.media3.session.SessionToken
import androidx.webkit.JavaScriptReplyProxy
import androidx.webkit.WebViewFeature
import com.google.common.util.concurrent.Futures
import com.google.common.util.concurrent.ListenableFuture
import org.json.JSONObject

@OptIn(UnstableApi::class)
internal class PlaybackBridge(context: Context) : Player.Listener {
    private val files = PlaybackFiles(context)
    private val handler = Handler(Looper.getMainLooper())
    private val waiting = ArrayDeque<JSONObject>()
    private var controller: MediaController? = null
    private var reply: JavaScriptReplyProxy? = null
    private var failed = false
    private var closed = false
    private val updatePosition = object : Runnable {
        override fun run() {
            val player = controller ?: return
            if (!player.isPlaying) return
            sendState(player)
            handler.postDelayed(this, 500)
        }
    }
    private val connection = MediaController.Builder(
        context, SessionToken(context, ComponentName(context, PlaybackService::class.java))
    ).setListener(object : MediaController.Listener {
        override fun onCustomCommand(
            controller: MediaController, command: SessionCommand, args: Bundle
        ): ListenableFuture<SessionResult> {
            if (command.customAction != QUEUE_TRANSPORT) {
                return Futures.immediateFuture(SessionResult(SessionError.ERROR_NOT_SUPPORTED))
            }
            send(JSONObject().put("transport", args.getString("action")))
            return Futures.immediateFuture(SessionResult(SessionResult.RESULT_SUCCESS))
        }

        override fun onDisconnected(controller: MediaController) {
            failed = true
            this@PlaybackBridge.controller = null
        }
    }).buildAsync()

    init {
        connection.addListener({
            if (!closed) {
                controller = runCatching { connection.get() }.getOrNull()
                failed = controller == null
                controller?.addListener(this)
                while (waiting.isNotEmpty()) dispatch(waiting.removeFirst())
            }
        }, context.mainExecutor)
    }

    fun receive(data: String, reply: JavaScriptReplyProxy) {
        if (closed || data.length > 270_000) return
        val request = runCatching { JSONObject(data) }.getOrNull() ?: return
        this.reply = reply
        if (controller == null && !failed && waiting.size < 64) waiting.add(request)
        else dispatch(request)
    }

    private fun dispatch(request: JSONObject) {
        val response = JSONObject().put("id", request.optInt("id"))
        runCatching {
            val player = checkNotNull(controller)
            when (request.getString("command")) {
                "beginFile" -> response.put("result", files.begin())
                "writeFile" -> files.write(request.getString("token"), request.getString("data"))
                "discardFile" -> files.discard(request.getString("token"))
                "source" -> setSource(player, request)
                "play" -> if (matchesSource(player, request)) player.play()
                "pause" -> player.pause()
                "seek" -> if (matchesSource(player, request)) {
                    player.seekTo((request.getDouble("position") * 1000).toLong().coerceAtLeast(0))
                }
                "volume" -> player.volume = request.getDouble("volume").toFloat().coerceIn(0f, 1f)
                "clear" -> {
                    clearPlayback(player, response)
                    return
                }
                else -> error("Unknown command")
            }
        }.onFailure {
            response.put("error", "The Android player could not complete this operation")
        }
        send(response)
    }

    private fun clearPlayback(player: MediaController, response: JSONObject) {
        val result = player.sendCustomCommand(CLEAR_PLAYBACK, Bundle.EMPTY)
        files.activate(null)
        result.addListener({
            val stopped = runCatching { result.get().resultCode }.getOrNull() == SessionResult.RESULT_SUCCESS
            if (!stopped) response.put("error", "The Android player could not stop playback")
            if (!closed) send(response)
        }, { command -> handler.post(command) })
    }

    private fun setSource(player: MediaController, request: JSONObject) {
        val source = request.getString("url")
        val token = source.takeIf { it.startsWith("aymmora-file:") }?.substringAfter(':')
        val uri = if (token != null) files.read(token) else Uri.parse(source).also {
            require(allowedAudio(it))
        }
        val artwork = Uri.parse(request.optString("artwork")).takeIf {
            it.scheme == "https" && ((it.host == HOST && it.path.orEmpty().startsWith("/api/albumaty/artwork/")) ||
                matchesHost(it.host, "albumaty.com"))
        }
        val metadata = MediaMetadata.Builder()
            .setTitle(request.optString("title"))
            .setArtist(request.optString("artist"))
            .setAlbumTitle(request.optString("album"))
            .setArtworkUri(artwork)
            .build()
        player.pause()
        player.setMediaItem(MediaItem.Builder()
            .setMediaId(request.getString("sourceId"))
            .setUri(uri)
            .setMediaMetadata(metadata)
            .build())
        files.activate(token)
        player.prepare()
    }

    private fun allowedAudio(uri: Uri): Boolean {
        val path = uri.path.orEmpty()
        return uri.scheme == "https" && uri.userInfo == null && uri.port in listOf(-1, 443) &&
            ((matchesHost(uri.host, "albumaty.com") && path.endsWith(".mp3", ignoreCase = true)) ||
                (matchesHost(uri.host, "esm3.com") && path.startsWith("/music/") && path.endsWith(".mp3")))
    }

    private fun matchesHost(host: String?, domain: String) = host == domain || host?.endsWith(".$domain") == true

    private fun matchesSource(player: Player, request: JSONObject) =
        player.currentMediaItem?.mediaId == request.optString("sourceId")

    private fun send(message: JSONObject) {
        if (WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_LISTENER)) {
            reply?.postMessage(message.toString())
        }
    }

    private fun sendState(player: Player) {
        val sourceId = player.currentMediaItem?.mediaId ?: return
        val terminal = when {
            player.playerError != null -> "error"
            player.playbackState == Player.STATE_ENDED -> "ended"
            else -> ""
        }
        val duration = player.duration.takeUnless { it == C.TIME_UNSET } ?: 0
        val state = JSONObject().put("sourceId", sourceId)
            .put("position", player.currentPosition / 1000.0)
            .put("duration", duration / 1000.0)
            .put("playing", player.isPlaying)
            .put("terminal", terminal)
        send(JSONObject().put("state", state))
    }

    override fun onEvents(player: Player, events: Player.Events) {
        sendState(player)
        handler.removeCallbacks(updatePosition)
        if (player.isPlaying) handler.postDelayed(updatePosition, 500)
    }

    fun close() {
        closed = true
        handler.removeCallbacks(updatePosition)
        controller?.removeListener(this)
        controller?.pause()
        controller?.clearMediaItems()
        MediaController.releaseFuture(connection)
        files.close()
        reply = null
    }
}
