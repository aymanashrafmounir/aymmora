package com.aymmora.player

import android.content.Context
import android.net.Uri
import android.util.Base64
import java.io.File
import java.util.UUID

/** Device audio stays in IndexedDB. ExoPlayer reads a temporary copy of the selected recording. */
internal class PlaybackFiles(context: Context) {
    private val folder = File(context.cacheDir, "playback")
    private val pending = mutableMapOf<String, File>()
    private var active: File? = null

    init {
        folder.mkdirs()
        folder.listFiles()?.forEach(File::delete)
    }

    fun begin(): String {
        require(pending.size < 4)
        val token = UUID.randomUUID().toString()
        pending[token] = File.createTempFile("recording-", ".audio", folder)
        return token
    }

    fun write(token: String, data: String) {
        val file = pending.getValue(token)
        require(data.length <= 256 * 1024)
        val bytes = Base64.decode(data, Base64.NO_WRAP)
        require(file.length() + bytes.size <= 60 * 1024 * 1024)
        file.appendBytes(bytes)
    }

    fun discard(token: String) {
        pending.remove(token)?.delete()
    }

    fun read(token: String) = Uri.fromFile(pending.getValue(token).also { require(it.length() > 0) })

    fun activate(token: String?) {
        active?.delete()
        active = token?.let(pending::remove)
    }

    fun close() {
        pending.keys.toList().forEach(::discard)
        activate(null)
    }
}
