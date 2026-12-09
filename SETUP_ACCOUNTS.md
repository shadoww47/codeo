# Setting up sign-in and Google Drive backup

Both are optional. Codeo works without them. You do the setup once, as the owner of the app.

## 1. Sign-in with Clerk (Discord, GitHub, Google, email)

1. Create a free application at https://dashboard.clerk.com.
2. Under **User and authentication**, turn on the methods you want: Email, Google, GitHub, Discord.
3. For Discord, Clerk shows a redirect URL. In https://discord.com/developers/applications create an application, open **OAuth2**, add that redirect URL, then copy the client ID and secret into Clerk's Discord settings. (In development Clerk's shared credentials work without this.)
4. In the Clerk dashboard open **Native applications**, enable the **Native API**, and add an Android app with package name `com.codeo.app` (needed for production instances).
5. Open **API keys** and copy the **publishable key** (starts with `pk_test_` or `pk_live_`).
6. Give it to the app, either way:
   - **At build time:** in GitHub, Settings, Secrets and variables, Actions, add a secret named `CODEO_CLERK_KEY`.
   - **At run time:** in the app, Settings, Account, paste it into "Clerk publishable key", then restart Codeo.

Signed-in devices: Settings, Account lists the sessions of the account. Each can be signed out, or all at once.

## 2. Google Drive backup

Codeo stores one encrypted file in the hidden app-data space of the person's Drive. Only Codeo can see it.

1. Open https://console.cloud.google.com and create a project.
2. **APIs and services, Library:** enable **Google Drive API**.
3. **OAuth consent screen:** choose External, fill the app name and your email, and add the scope `https://www.googleapis.com/auth/drive.appdata`. While the app is in Testing, add your Google account under **Test users**.
4. **Credentials, Create credentials, OAuth client ID:** type **Android**, package name `com.codeo.app`, and the **SHA-1** of the key that signs the release APK. Get it with:
   `keytool -list -v -keystore codeo-release.keystore -alias kryptx` (the alias stays `kryptx`).
   Add a second client for any debug key you also use.
5. Nothing else goes into the app: Google identifies Codeo by its package name and signing key.

In the app: Settings, Account, Google Drive backup, **Connect Drive**, set a passphrase, then **Back up now**. On another phone: sign in, connect Drive, enter the same passphrase, tap **Restore from Drive**.

## Notes

- The passphrase cannot be recovered. Without it the backup cannot be opened.
- API keys are never uploaded.
- Auto backup runs after each chat when "Back up automatically" is on.
