package com.codeo.app

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.IntentSenderRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.horizontalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Surface
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.google.android.gms.auth.api.identity.Identity
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** Settings > Google Drive backup: connect, passphrase, automatic or manual backup, restore. */
@Composable
fun AccountPage(vm: MainViewModel) {
    val ctx = LocalContext.current
    val s = vm.settings
    val scope = rememberCoroutineScope()
    SectionTitle("Google Drive backup")
    AcCard {
        var connected by remember { mutableStateOf(s.driveConnected) }
        var pass by remember { mutableStateOf(s.drivePass) }
        var auto by remember { mutableStateOf(s.driveAuto) }
        var status by remember { mutableStateOf("") }
        var busy by remember { mutableStateOf(false) }
        val launcher = rememberLauncherForActivityResult(ActivityResultContracts.StartIntentSenderForResult()) { r ->
            val ok = runCatching { Identity.getAuthorizationClient(ctx).getAuthorizationResultFromIntent(r.data).accessToken != null }.getOrDefault(false)
            connected = ok; s.driveConnected = ok
            status = if (ok) "Google Drive connected." else "Google Drive was not connected."
        }
        Text("Your chats and settings are encrypted on this phone with your passphrase, then saved in a hidden folder of your Google Drive that only Codeo can see. API keys are never uploaded. You need the passphrase to restore on another phone, and it cannot be recovered.", fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
        Row(Modifier.padding(top = 10.dp), verticalAlignment = Alignment.CenterVertically) {
            Text(if (connected) "Connected" else "Not connected", modifier = Modifier.weight(1f), fontWeight = FontWeight.Medium)
            OutlinedButton(onClick = {
                Identity.getAuthorizationClient(ctx).authorize(DriveSync.request())
                    .addOnSuccessListener { res ->
                        if (res.hasResolution()) launcher.launch(IntentSenderRequest.Builder(res.pendingIntent!!.intentSender).build())
                        else { connected = true; s.driveConnected = true; status = "Google Drive connected." }
                    }
                    .addOnFailureListener { status = "Google sign-in failed: " + (it.message ?: "unknown error").take(120) }
            }) { Text(if (connected) "Reconnect" else "Connect Drive") }
        }
        OutlinedTextField(
            value = pass, onValueChange = { pass = it; s.drivePass = it }, label = { Text("Backup passphrase") }, singleLine = true,
            visualTransformation = PasswordVisualTransformation(), modifier = Modifier.fillMaxWidth().padding(top = 8.dp),
        )
        Row(Modifier.padding(top = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            Switch(checked = auto, onCheckedChange = { auto = it; s.driveAuto = it })
            Spacer(Modifier.width(10.dp))
            Text("Back up automatically after chats")
        }
        Row(Modifier.padding(top = 10.dp).horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Button(enabled = connected && pass.isNotEmpty() && !busy, onClick = {
                busy = true; status = "Backing up..."
                scope.launch {
                    val err = withContext(Dispatchers.IO) { DriveSync.backup(ctx, s) }
                    status = err ?: "Backed up."
                    busy = false
                }
            }) { Text("Back up now") }
            OutlinedButton(enabled = connected && pass.isNotEmpty() && !busy, onClick = {
                busy = true; status = "Restoring..."
                scope.launch {
                    val n = withContext(Dispatchers.IO) { DriveSync.restore(ctx, s) }
                    status = when {
                        n >= 0 -> "Restored $n chat${if (n == 1) "" else "s"}."
                        n == -2 -> "No backup found in this Google account."
                        n == -3 -> "Wrong passphrase, or no passphrase set."
                        else -> "Could not restore. Check your connection and Drive connection."
                    }
                    if (n >= 0) vm.version++
                    busy = false
                }
            }) { Text("Restore from Drive") }
        }
        if (s.lastDriveBackup > 0) Text("Last backup: " + java.text.DateFormat.getDateTimeInstance().format(java.util.Date(s.lastDriveBackup)), fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 8.dp))
        if (status.isNotEmpty()) Text(status, fontSize = 13.sp, modifier = Modifier.padding(top = 6.dp))
    }
}

@Composable
private fun AcCard(content: @Composable () -> Unit) {
    Surface(shape = RoundedCornerShape(10.dp), color = MaterialTheme.colorScheme.surface, border = androidx.compose.foundation.BorderStroke(1.dp, MaterialTheme.colorScheme.outline), modifier = Modifier.fillMaxWidth().padding(vertical = 5.dp)) {
        Column(Modifier.padding(16.dp)) { content() }
    }
}
