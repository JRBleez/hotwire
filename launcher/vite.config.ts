import { execSync } from 'node:child_process'
import { defineConfig } from 'vite'

function git(args: string): string {
  try {
    return execSync(`git ${args}`, { stdio: ['ignore', 'pipe', 'ignore'] }).toString().trim()
  } catch {
    return ''
  }
}

/** The build's short commit, shown beside the version so test builds can be told apart. */
function buildId(): string {
  const sha = process.env.GITHUB_SHA
  if (sha) return sha.slice(0, 7)
  return git('rev-parse --short=7 HEAD') || 'dev'
}

/**
 * The version with our edit number: the last release plus how many commits since it,
 * so the second change after v0.8.2 is "0.8.2.2" and a release build is just "0.8.3".
 * The app's own version number only changes when a release is made.
 */
function editLabel(): string {
  // A four-part tag (v0.8.3.41) counts on from its own number.
  const m = /^v(\d+\.\d+\.\d+)(?:\.(\d+))?-(\d+)-g[0-9a-f]+$/.exec(git('describe --tags --match "v*" --long'))
  if (!m) return ''
  const edit = Number(m[2] ?? 0) + Number(m[3])
  return edit === 0 ? m[1] : `${m[1]}.${edit}`
}

/** Whether this commit is a release itself (its v* tag), not a test build counted from one. */
function isStable(): boolean {
  return /^v\d+\.\d+\.\d+(?:\.\d+)?-0-g[0-9a-f]+$/.test(git('describe --tags --match "v*" --long'))
}

export default defineConfig({
  define: {
    __HOTWIRE_BUILD__: JSON.stringify(buildId()),
    __HOTWIRE_EDIT__: JSON.stringify(editLabel()),
    __HOTWIRE_STABLE__: JSON.stringify(isStable()),
  },
})
