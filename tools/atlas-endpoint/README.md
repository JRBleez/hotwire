# Controls atlas endpoint

A Cloudflare Worker with a D1 database (`hotwire-atlas`). The launcher uploads control modes the
atlas doesn't know yet, only for players who agreed (launcher `atlas_share.rs`). It stores the
mode's fingerprint, the situation, the inputs, a count, and a random per-install id; no IP
addresses or personal data.

Deploy: add the repository secret `CLOUDFLARE_API_TOKEN`, then run the "atlas endpoint" workflow
(Actions tab), or `npx wrangler deploy` here. Then set `ENDPOINT` in
`launcher/src-tauri/src/atlas_share.rs` to `https://hotwire-atlas.<subdomain>.workers.dev/v1/atlas`.

Read the data: `SELECT situation, installs, count FROM modes ORDER BY installs DESC;`
