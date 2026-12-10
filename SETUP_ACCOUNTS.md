# Setting up Google Drive backup

Optional. Codeo works without it and has no accounts or sign-in. You do the setup once, as the owner of the app.

## Google Drive backup

Codeo stores one encrypted file in the hidden app-data space of the person's Drive. Only Codeo can see it.

1. Open https://console.cloud.google.com and create a project.
2. **APIs and services, Library:** enable **Google Drive API**.
3. **OAuth consent screen:** choose External, fill the app name and your email, and add the scope `https://www.googleapis.com/auth/drive.appdata`. While the app is in Testing, add your Google account under **Test users**.
4. **Credentials, Create credentials, OAuth client ID:** type **Android**, package name `com.codeo.app`, and the **SHA-1** of the key that signs the release APK. Get it with:
   `keytool -list -v -keystore codeo-release.keystore -alias kryptx` (the alias stays `kryptx`).
   Add a second client for any debug key you also use.
5. Nothing else goes into the app: Google identifies Codeo by its package name and signing key.

In the app: Settings, Google Drive backup, **Connect Drive**, set a passphrase, then **Back up now**. On another phone: connect the same Google account, enter the same passphrase, tap **Restore from Drive**.

## Notes

- The passphrase cannot be recovered. Without it the backup cannot be opened.
- API keys are never uploaded.
- Auto backup runs after each chat when "Back up automatically" is on.
