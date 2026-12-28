// Hotwire controls atlas endpoint (Cloudflare Worker + D1).
//
// POST /v1/atlas  {v: 1, install, hotwire, game_build, modes: [{fp, situation, controls}]}
//   install:   a random id the launcher made (32 hex), so one player counts once a mode
//   fp:        the mode's fingerprint (16 hex)
//   situation: where the player was ("screen=world seat=Driver ...")
//   controls:  ["source:control", ...], the inputs the game read in that mode
// GET /v1/health  -> ok
//
// Nothing else is accepted or stored: no IP address, no names, no files.

const HEX32 = /^[0-9a-f]{32}$/;
const HEX16 = /^[0-9a-f]{16}$/;
const PAIR = /^[A-Za-z0-9_]{1,24}:[A-Za-z0-9_]{1,48}$/;
const SITUATION = /^[A-Za-z0-9_=. -]{1,160}$/;
const VERSION = /^[0-9A-Za-z._ ()-]{0,40}$/;
const MAX_MODES = 200;
const MAX_CONTROLS = 800;
const MAX_UPLOADS_A_DAY = 30;

function reply(status, body) {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "content-type": "application/json", "cache-control": "no-store" },
  });
}

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    if (request.method === "GET" && url.pathname === "/v1/health") return reply(200, { ok: true });
    if (request.method !== "POST" || url.pathname !== "/v1/atlas") return reply(404, { error: "not found" });
    const length = Number(request.headers.get("content-length") || 0);
    if (length > 512 * 1024) return reply(413, { error: "too large" });

    let body;
    try {
      body = await request.json();
    } catch {
      return reply(400, { error: "bad json" });
    }
    if (!body || body.v !== 1 || !HEX32.test(body.install) || !Array.isArray(body.modes)) {
      return reply(400, { error: "bad upload" });
    }
    const hotwire = VERSION.test(body.hotwire || "") ? body.hotwire || null : null;
    const gameBuild = VERSION.test(body.game_build || "") ? body.game_build || null : null;
    const modes = body.modes.slice(0, MAX_MODES).filter(
      (m) =>
        m &&
        HEX16.test(m.fp) &&
        SITUATION.test(m.situation) &&
        Array.isArray(m.controls) &&
        m.controls.length <= MAX_CONTROLS &&
        m.controls.every((c) => typeof c === "string" && PAIR.test(c)),
    );

    const day = new Date().toISOString().slice(0, 10);
    const now = new Date().toISOString();
    const seen = await env.DB.prepare("SELECT n FROM uploads WHERE install = ?1 AND day = ?2")
      .bind(body.install, day)
      .first();
    if (seen && seen.n >= MAX_UPLOADS_A_DAY) return reply(429, { error: "enough for today" });

    const statements = [
      env.DB.prepare(
        "INSERT INTO uploads (install, day, n) VALUES (?1, ?2, 1) ON CONFLICT (install, day) DO UPDATE SET n = n + 1",
      ).bind(body.install, day),
    ];
    for (const m of modes) {
      const controls = JSON.stringify([...new Set(m.controls)].sort());
      statements.push(
        env.DB.prepare(
          "INSERT INTO modes (fp, situation, controls, first_seen, last_seen, hotwire, game_build) VALUES (?1, ?2, ?3, ?4, ?4, ?5, ?6) " +
            "ON CONFLICT (fp) DO UPDATE SET count = count + 1, last_seen = ?4",
        ).bind(m.fp, m.situation, controls, now, hotwire, gameBuild),
        env.DB.prepare(
          "INSERT OR IGNORE INTO sightings (fp, install, situation, at) VALUES (?1, ?2, ?3, ?4)",
        ).bind(m.fp, body.install, m.situation, now),
      );
    }
    await env.DB.batch(statements);
    // How many players have each mode (from the sightings).
    // (D1 takes at most 100 bound values a statement, so in groups of 90.)
    for (let i = 0; i < modes.length; i += 90) {
      const group = modes.slice(i, i + 90);
      await env.DB.prepare(
        `UPDATE modes SET installs = (SELECT COUNT(DISTINCT install) FROM sightings WHERE sightings.fp = modes.fp) WHERE fp IN (${group.map((_, j) => `?${j + 1}`).join(",")})`,
      )
        .bind(...group.map((m) => m.fp))
        .run();
    }
    return reply(200, { ok: true, stored: modes.length });
  },
};
