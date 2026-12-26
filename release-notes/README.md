# Release notes

`v<version>.md` is the text of that release's GitHub page. Pushing the tag `v<version>` builds
the release on GitHub Actions and publishes it with this file as its notes (without a file, the
list of changes since the last release is used). The launcher's "What's new" window shows the
file's "What's new" section after an update.

Every push to main also publishes a test build (`test-<version>`, a pre-release) with the list
of changes since the previous test build.

Versions count from the last tag: a tag is `v0.8.3.<n>` where `<n>` is the last tag's number plus
the commits since it, the same number Hotwire shows for that build.
