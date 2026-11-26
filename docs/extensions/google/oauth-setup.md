---
title: "OAuth Setup"
description: "One-time setup for any Google extension in BrassClaw"
---

> **Current scope / source correction — 2026-11-26 (F90):** Loopback OAuth correction: the browser follows redirect_uri to its own 127.0.0.1 callback. For a remote listener, establish an authorized SSH local forward from that browser machine to the configured server-loopback callback port. Google does not need a public inbound connection to that callback listener. Keep the port private; allow the actual SSH tunnel instead of opening port 9876 publicly. Old host/account examples are historical, not current login credentials. See [implementation-status.md](../../implementation-status.md) for current scope.


All Google extensions share the same OAuth 2.0 setup. Complete these steps once — you can reuse the same Google Cloud project and credentials for every Google extension you install.

---

<Steps>

<Step title="Create a Google Cloud Project">

Go to [Google Cloud Console](https://console.cloud.google.com) and create a new project (or select an existing one).

1. Click **Select a project** → **New Project**
2. Give it a name (e.g. `brassclaw`) and click **Create**

</Step>

<Step title="Create OAuth 2.0 Credentials">

Go to [**Google Auth Platform → Clients**](https://console.cloud.google.com/auth/clients) and create a new client:

1. Click **Create client**
2. Set **Application type** to **Web application**
3. Give it a name (e.g. `brassclaw`)
4. Under **Authorized redirect URIs**, click **+ Add URI** and enter:

   ```
   http://127.0.0.1:9876/callback
   ```

5. Click **Create** and copy the **Client ID** and **Client Secret** shown

</Step>

<Step title="Add Test Users">

Since the app is in **Testing** mode, only explicitly added users can authorize it. Go to [**Google Auth Platform → Audience**](https://console.cloud.google.com/auth/audience), scroll down to **Test users**, and click **+ Add users**.

Add the Google account(s) that will use the extension. The app supports up to 100 test users before requiring verification.

<Info>
Only test users can complete the OAuth flow while the app is in Testing mode. If you get an "access blocked" error, make sure your account is listed here.
</Info>

</Step>

<Step title="Open the SSH Tunnel">
The browser follows the callback to its own loopback address. If BrassClaw listens on a remote server, forward that browser machine’s configured local callback port to the remote loopback listener. Google does not connect to the private callback port on your server.

Open a new SSH session using port forwarding:

```bash
# Example placeholders: replace with the actual authorized SSH account,
# SSH port and callback port from the selected setup contract.
ssh -N -p <SSH_PORT> -L 127.0.0.1:<CALLBACK_PORT>:127.0.0.1:<CALLBACK_PORT> <SSH_USER>@<SSH_HOST>
```

Keep this terminal session open while completing the OAuth flow.

<Info>
The port forwarding will remain active as long as the SSH session remains open, and automatically closes when you exit the session.
</Info>

<Tip>
Allow the authorized SSH connection and local forwarding. Do not open the loopback callback port publicly; keep the configured redirect URI consistent with the tunnel.
</Tip>


</Step>

<Step title="Set Environment Variables">

Once connected via SSH, export your OAuth credentials as environment variables:

```bash
export GOOGLE_OAUTH_CLIENT_ID=<your-client-id>
export GOOGLE_OAUTH_CLIENT_SECRET=<your-client-secret>
```

</Step>

</Steps>

You're ready to install any Google extension. Return to the extension page to complete the remaining steps.
