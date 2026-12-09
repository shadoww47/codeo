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
import com.clerk.api.Clerk
import com.google.android.gms.auth.api.identity.Identity
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** Name of the signed-in person, or null when signed out (or sign-in is not set up). */
@Composable
fun accountName(): String? {
    val ctx = LocalContext.current
    if (!Account.enabled(ctx)) return null
    val user by Clerk.userFlow.collectAsState(initial = null)
    return user?.let { it.firstName?.takeIf { n -> n.isNotBlank() } ?: "you" }
}

/** Pop-ups shown over the app: ask to sign in once (with Skip), then a welcome with the Drive backup offer. */
@Composable
fun AccountPopups(vm: MainViewModel, openAccount: () -> Unit) {
    val ctx = LocalContext.current
    if (!Account.enabled(ctx)) return
    val s = vm.settings
    val user by Clerk.userFlow.collectAsState(initial = null)
    var ask by remember { mutableStateOf(!s.loginSkipped) }
    var welcome by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    if (user == null && ask) AlertDialog(
        onDismissRequest = { ask = false; s.loginSkipped = true },
        title = { Text("Sign in to Codeo") },
        text = { Text("Sign in with Discord, GitHub, Google or email to keep the same account on every phone and back up your chats to your Google Drive. You can skip this and use Codeo without an account.") },
        confirmButton = {
            TextButton(onClick = {
                scope.launch {
                    Clerk.auth.startHostedAuth()
                }
                ask = false
            }) { Text("Sign in") }
        },
        dismissButton = { TextButton(onClick = { ask = false; s.loginSkipped = true }) { Text("Skip") } },
    )
    if (user != null && (welcome || !s.welcomeShown)) AlertDialog(
        onDismissRequest = { welcome = false; s.welcomeShown = true },
        title = { Text("Welcome, " + (user?.firstName?.takeIf { it.isNotBlank() } ?: "there")) },
        text = { Text("You are signed in. Turn on Google Drive backup to keep your chats safe and bring them to another phone.") },
        confirmButton = { TextButton(onClick = { welcome = false; s.welcomeShown = true; openAccount() }) { Text("Set up backup") } },
        dismissButton = { TextButton(onClick = { welcome = false; s.welcomeShown = true }) { Text("Not now") } },
    )
}

/** Settings > Account: sign-in, signed-in devices, and Google Drive backup. */
@Composable
fun AccountPage(vm: MainViewModel) {
    val ctx = LocalContext.current
    val s = vm.settings
    val scope = rememberCoroutineScope()
    SectionTitle("Account")
    if (!Account.enabled(ctx)) {
        AcCard {
            var k by remember { mutableStateOf(s.clerkKey) }
            Text("Sign-in is not set up yet. Create a free app at clerk.com, turn on Discord, GitHub, Google and email, then paste its publishable key here (it starts with pk_). Restart Codeo afterwards. The guide is SETUP_ACCOUNTS.md in the repository.", fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
            OutlinedTextField(value = k, onValueChange = { k = it; s.clerkKey = it }, label = { Text("Clerk publishable key") }, singleLine = true, modifier = Modifier.fillMaxWidth().padding(top = 8.dp))
        }
    } else {
        val user by Clerk.userFlow.collectAsState(initial = null)
        var sessions by remember { mutableStateOf(runCatching { Clerk.client.sessions }.getOrDefault(emptyList())) }
        AcCard {
            if (user == null) {
                Text("You are not signed in.", fontWeight = FontWeight.Medium)
                Text("Sign in to use the same account on every phone.", fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 4.dp))
                Button(onClick = { scope.launch { Clerk.auth.startHostedAuth(); sessions = runCatching { Clerk.client.sessions }.getOrDefault(emptyList()) } }, modifier = Modifier.padding(top = 10.dp)) { Text("Sign in") }
            } else {
                Text("Signed in as " + (user?.firstName?.takeIf { it.isNotBlank() } ?: "you"), fontWeight = FontWeight.Medium)
                Row(Modifier.padding(top = 10.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedButton(onClick = { scope.launch { Clerk.auth.signOut(); sessions = emptyList() } }) { Text("Sign out") }
                    OutlinedButton(onClick = {
                        scope.launch {
                            sessions.forEach { runCatching { Clerk.auth.revokeSession(it) } }
                            sessions = runCatching { Clerk.client.sessions }.getOrDefault(emptyList())
                        }
                    }) { Text("Sign out everywhere") }
                }
            }
        }
        if (user != null) {
            SectionTitle("Signed-in devices")
            AcCard {
                if (sessions.isEmpty()) Text("No other sessions found.", fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                sessions.forEachIndexed { i, se ->
                    val here = Clerk.session?.id == se.id
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text((if (here) "This phone" else "Device ${i + 1}") + "  (" + se.id.takeLast(5) + ")", modifier = Modifier.weight(1f).padding(vertical = 8.dp))
                        TextButton(onClick = { scope.launch { runCatching { Clerk.auth.revokeSession(se) }; sessions = runCatching { Clerk.client.sessions }.getOrDefault(emptyList()) } }) { Text("Sign out") }
                    }
                }
                TextButton(onClick = { sessions = runCatching { Clerk.client.sessions }.getOrDefault(emptyList()) }) { Text("Refresh") }
            }
        }
    }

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
