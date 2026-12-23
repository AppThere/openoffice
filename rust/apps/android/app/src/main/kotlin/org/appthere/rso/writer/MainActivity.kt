package org.appthere.rso.writer

import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.viewModels
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.launch
import android.net.Uri

class MainActivity : ComponentActivity() {
    private val model: WriterModel by viewModels()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        if (savedInstanceState == null) openFrom(intent)
        setContent {
            MaterialTheme(colorScheme = if (isSystemInDarkTheme()) darkColorScheme() else lightColorScheme()) {
                val scope = rememberCoroutineScope()
                var creating by remember { mutableStateOf<CompletableDeferred<Uri?>?>(null) }
                val open = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
                    uri?.let { keep(it); model.open(it) }
                }
                val create = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("*/*")) { uri ->
                    uri?.let(::keep)
                    creating?.complete(uri)
                    creating = null
                }
                LaunchedEffect(model) {
                    model.systemAsks.collect { ask ->
                        when (ask) {
                            SystemAsk.Open -> open.launch(OPENABLE)
                            is SystemAsk.Create -> {
                                creating = ask.answer
                                create.launch(ask.name)
                            }
                            SystemAsk.Finish -> finish()
                        }
                    }
                }
                // Back leaves editing first, then asks to save before closing.
                BackHandler {
                    if (model.editing) model.editing = false
                    else scope.launch { if (model.canClose()) finish() }
                }
                WriterScreen(model)
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        openFrom(intent)
    }

    private fun openFrom(intent: Intent?) {
        if (intent?.action == Intent.ACTION_VIEW) intent.data?.let(model::open)
    }

    /** Keeps access to a picked document after the app restarts, where the provider allows it. */
    private fun keep(uri: Uri) {
        runCatching {
            contentResolver.takePersistableUriPermission(
                uri,
                Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION,
            )
        }
    }

    companion object {
        val OPENABLE = arrayOf(
            "application/vnd.oasis.opendocument.text",
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
            "application/msword",
            "application/rtf",
            "text/plain",
        )
    }
}
