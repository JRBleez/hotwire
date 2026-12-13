import { execSync } from 'node:child_process'
import { defineConfig } from 'vite'

/** The build's short commit, shown beside the version so test builds can be told apart. */
function buildId(): string {
  const sha = process.env.GITHUB_SHA
  if (sha) return sha.slice(0, 7)
  try {
    return execSync('git rev-parse --short=7 HEAD', { stdio: ['ignore', 'pipe', 'ignore'] }).toString().trim() || 'dev'
  } catch {
    return 'dev'
  }
}

export default defineConfig({
  define: { __HOTWIRE_BUILD__: JSON.stringify(buildId()) },
})
