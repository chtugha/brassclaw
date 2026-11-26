# Local CLI and WebUI

The standalone binary is `brassclaw-reborn`; a subcommand is required.
Use `brassclaw-reborn run --help` for the stdin REPL and
`brassclaw-reborn serve --help` for the WebUI gateway.
The server uses `BRASSCLAW_REBORN_WEBUI_TOKEN` and
`BRASSCLAW_REBORN_WEBUI_USER_ID`; configure the actual intended identity and
credential without publishing their values. Do not reuse removed TUI key tables
or v1 gateway endpoints.

Current route and middleware ownership: [webui_serve.rs](../../../crates/brassclaw_reborn_composition/src/webui_serve.rs). Source support is not a deployed end-to-end acceptance claim.
