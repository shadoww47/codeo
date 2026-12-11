package com.codeo.app

import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.speech.RecognitionListener
import android.speech.RecognizerIntent
import android.speech.SpeechRecognizer

/** Speech-to-text for the prompt box and voice mode. Needs the RECORD_AUDIO permission (the screen asks for it). */
class Dictation(private val ctx: Context) {
    private var rec: SpeechRecognizer? = null
    private val main = Handler(Looper.getMainLooper())
    @Volatile private var session = 0

    val available: Boolean get() = SpeechRecognizer.isRecognitionAvailable(ctx)

    /** BCP-47 tag such as en-GB; empty = the phone language. */
    var language: String = ""

    /** Other languages the speaker may mix in (helps with, for example, Hindi and English in one sentence). */
    var alsoLanguages: List<String> = emptyList()

    /** How many quiet starts are retried silently before the failure is reported. */
    var quietRetries: Int = 1

    fun start(onPartialText: (String) -> Unit, onFinalText: (String) -> Unit, onFail: (String) -> Unit) {
        stop()
        if (!available) {
            onFail("Speech recognition is not available on this device.")
            return
        }
        val id = ++session
        begin(id, 0, onPartialText, onFinalText, onFail)
    }

    private fun begin(id: Int, attempt: Int, onPartialText: (String) -> Unit, onFinalText: (String) -> Unit, onFail: (String) -> Unit) {
        if (id != session) return
        val r = SpeechRecognizer.createSpeechRecognizer(ctx)
        var lastPartial = ""
        var done = false
        fun retry(delayMs: Long) {
            runCatching { r.destroy() }
            if (rec === r) rec = null
            main.postDelayed({ begin(id, attempt + 1, onPartialText, onFinalText, onFail) }, delayMs)
        }
        r.setRecognitionListener(object : RecognitionListener {
            override fun onReadyForSpeech(params: Bundle?) {}
            override fun onBeginningOfSpeech() {}
            override fun onRmsChanged(rmsdB: Float) {}
            override fun onBufferReceived(buffer: ByteArray?) {}
            override fun onEndOfSpeech() {}
            override fun onEvent(eventType: Int, params: Bundle?) {}
            override fun onError(error: Int) {
                if (done || id != session) return
                done = true
                // keep whatever was heard instead of throwing it away
                if (lastPartial.isNotBlank() && (error == SpeechRecognizer.ERROR_NO_MATCH || error == SpeechRecognizer.ERROR_SPEECH_TIMEOUT)) { onFinalText(lastPartial); return }
                val quiet = error == SpeechRecognizer.ERROR_NO_MATCH || error == SpeechRecognizer.ERROR_SPEECH_TIMEOUT
                val busy = error == SpeechRecognizer.ERROR_RECOGNIZER_BUSY || error == SpeechRecognizer.ERROR_CLIENT
                if ((quiet && attempt < quietRetries) || (busy && attempt < 2)) { retry(if (busy) 500 else 150); return }
                onFail(
                    when (error) {
                        SpeechRecognizer.ERROR_NO_MATCH, SpeechRecognizer.ERROR_SPEECH_TIMEOUT, SpeechRecognizer.ERROR_RECOGNIZER_BUSY, SpeechRecognizer.ERROR_CLIENT, SpeechRecognizer.ERROR_AUDIO -> "Did not catch that."
                        SpeechRecognizer.ERROR_INSUFFICIENT_PERMISSIONS -> "Allow the microphone for Codeo first."
                        SpeechRecognizer.ERROR_NETWORK, SpeechRecognizer.ERROR_NETWORK_TIMEOUT -> "No network for speech recognition."
                        SpeechRecognizer.ERROR_LANGUAGE_NOT_SUPPORTED, SpeechRecognizer.ERROR_LANGUAGE_UNAVAILABLE -> "This phone's speech service does not support that language. Pick another in Voice settings."
                        else -> "Speech recognition failed ($error)."
                    },
                )
            }

            override fun onPartialResults(partialResults: Bundle?) {
                if (id != session) return
                partialResults?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)?.firstOrNull()?.let { lastPartial = it; onPartialText(it) }
            }

            override fun onResults(results: Bundle?) {
                if (done || id != session) return
                done = true
                val t = results?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)?.firstOrNull() ?: lastPartial
                onFinalText(t)
            }
        })
        rec = r
        val tag = language.ifBlank { java.util.Locale.getDefault().toLanguageTag() }
        r.startListening(
            Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH).apply {
                putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
                putExtra(RecognizerIntent.EXTRA_PARTIAL_RESULTS, true)
                putExtra(RecognizerIntent.EXTRA_LANGUAGE, tag)
                putExtra(RecognizerIntent.EXTRA_LANGUAGE_PREFERENCE, tag)
                if (alsoLanguages.isNotEmpty()) putStringArrayListExtra(RecognizerIntent.EXTRA_SUPPORTED_LANGUAGES, ArrayList(listOf(tag) + alsoLanguages.filter { it != tag }))
                putExtra(RecognizerIntent.EXTRA_MAX_RESULTS, 1)
                putExtra(RecognizerIntent.EXTRA_CALLING_PACKAGE, ctx.packageName)
                // wait longer for a pause before deciding the sentence is over
                putExtra(RecognizerIntent.EXTRA_SPEECH_INPUT_COMPLETE_SILENCE_LENGTH_MILLIS, 3000L)
                putExtra(RecognizerIntent.EXTRA_SPEECH_INPUT_POSSIBLY_COMPLETE_SILENCE_LENGTH_MILLIS, 2500L)
                putExtra(RecognizerIntent.EXTRA_SPEECH_INPUT_MINIMUM_LENGTH_MILLIS, 2500L)
            },
        )
    }

    fun stop() {
        session++
        main.removeCallbacksAndMessages(null)
        rec?.run {
            runCatching { stopListening() }
            runCatching { destroy() }
        }
        rec = null
    }
}
