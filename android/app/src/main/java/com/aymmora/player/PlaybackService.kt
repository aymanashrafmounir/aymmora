package com.aymmora.player

import android.app.PendingIntent
import android.content.Intent
import android.os.Bundle
import androidx.annotation.OptIn
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.ForwardingPlayer
import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.session.MediaSession
import androidx.media3.session.MediaSessionService
import androidx.media3.session.SessionCommand
import androidx.media3.session.SessionResult
import com.google.common.util.concurrent.Futures
import com.google.common.util.concurrent.ListenableFuture

internal const val QUEUE_TRANSPORT = "com.aymmora.player.QUEUE_TRANSPORT"
internal val CLEAR_PLAYBACK = SessionCommand("com.aymmora.player.CLEAR_PLAYBACK", Bundle.EMPTY)

@OptIn(UnstableApi::class)
class PlaybackService : MediaSessionService() {
    private lateinit var player: ExoPlayer
    private lateinit var session: MediaSession

    override fun onCreate() {
        super.onCreate()
        player = ExoPlayer.Builder(this)
            .setAudioAttributes(AudioAttributes.DEFAULT, true)
            .setHandleAudioBecomingNoisy(true)
            .setWakeMode(C.WAKE_MODE_NETWORK)
            .build()
        val transport = object : ForwardingPlayer(player) {
            override fun getAvailableCommands(): Player.Commands = super.getAvailableCommands().buildUpon()
                .addAll(Player.COMMAND_SEEK_TO_NEXT, Player.COMMAND_SEEK_TO_NEXT_MEDIA_ITEM,
                    Player.COMMAND_SEEK_TO_PREVIOUS, Player.COMMAND_SEEK_TO_PREVIOUS_MEDIA_ITEM)
                .build()

            override fun isCommandAvailable(command: Int) = availableCommands.contains(command)
            override fun seekToNext() = sendTransport("next")
            override fun seekToNextMediaItem() = seekToNext()
            override fun seekToPrevious() = sendTransport("previous")
            override fun seekToPreviousMediaItem() = seekToPrevious()
        }
        val open = Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP)
        session = MediaSession.Builder(this, transport)
            .setSessionActivity(PendingIntent.getActivity(this, 0, open, PendingIntent.FLAG_IMMUTABLE))
            .setCallback(object : MediaSession.Callback {
                override fun onConnect(session: MediaSession, controller: MediaSession.ControllerInfo):
                    MediaSession.ConnectionResult {
                    val defaults = super.onConnect(session, controller)
                    if (controller.uid == applicationInfo.uid) {
                        return MediaSession.ConnectionResult.AcceptedResultBuilder(session)
                            .setAvailableSessionCommands(defaults.availableSessionCommands.buildUpon()
                                .add(CLEAR_PLAYBACK).build())
                            .build()
                    }
                    val commands = defaults.availablePlayerCommands.buildUpon()
                        .remove(Player.COMMAND_SET_MEDIA_ITEM)
                        .remove(Player.COMMAND_CHANGE_MEDIA_ITEMS)
                        .build()
                    return MediaSession.ConnectionResult.AcceptedResultBuilder(session)
                        .setAvailablePlayerCommands(commands)
                        .build()
                }

                override fun onCustomCommand(
                    session: MediaSession, controller: MediaSession.ControllerInfo, command: SessionCommand, args: Bundle
                ): ListenableFuture<SessionResult> {
                    if (controller.uid != applicationInfo.uid || command != CLEAR_PLAYBACK) {
                        return super.onCustomCommand(session, controller, command, args)
                    }
                    player.stop()
                    player.clearMediaItems()
                    return Futures.immediateFuture(SessionResult(SessionResult.RESULT_SUCCESS))
                }
            })
            .build()
    }

    private fun sendTransport(action: String) {
        session.broadcastCustomCommand(SessionCommand(QUEUE_TRANSPORT, Bundle.EMPTY), Bundle().apply {
            putString("action", action)
        })
    }

    override fun onGetSession(controllerInfo: MediaSession.ControllerInfo): MediaSession = session

    override fun onTaskRemoved(rootIntent: Intent?) {
        player.pause()
        player.clearMediaItems()
        stopSelf()
    }

    override fun onDestroy() {
        session.release()
        player.release()
        super.onDestroy()
    }
}
