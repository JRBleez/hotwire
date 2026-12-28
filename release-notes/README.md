# Release notes

`v<version>.md` is the text of that release's GitHub page. Pushing the tag `v<version>` builds
the release on GitHub Actions and publishes it with this file as its notes (without a file, the
list of changes since the last release is used). The launcher shows the file's "What's new"
section after an update and on the Updates page. Keep the file plain Markdown that starts with that
section: older launchers show the page as it is, so no HTML, pictures or badges (those are for the
repository's README).

`next.md` is the draft for the next release. When it goes out, rename it to `v<version>.md` and put
the version in its heading.

Every push to main also publishes a test build (`test-<version>`, a pre-release) with the list
of changes since the previous test build.

Versions count from the last tag: a tag is `v0.8.3.<n>` where `<n>` is the last tag's number plus
the commits since it, the same number Hotwire shows for that build.
