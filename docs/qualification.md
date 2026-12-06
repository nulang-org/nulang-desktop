# P0 qualification instructions

The runtime is the public-repository CI artifact from Core's experimental
security-refresh PR [#2920](https://github.com/nulang-org/nulang/pull/2920).

- PR head: `8e25bc0e2d320a8110f60128121ce99caea56bfe`
- CI merge commit: `173781f819d1b17f4e150d98e739ac9c46252970`
- Identical tree for both: `2561502739ace76acf602fe6554def1ada4fb028`
- [CI run 47665709463](https://github.com/nulang-org/nulang/actions/runs/47665709463)
  succeeded; release-build and audit/Clippy jobs passed.
- Artifact ID: `15996540889`; archive SHA-256:
  `941bd35eb4cec13117f4ca9f87f187c5093a48f1e7fdc3f75efb6fa0d2032bd8`.
- Executable SHA-256:
  `961b37bd4adb06e9dc855b21e5877a08151d10a5fa292b727a14bbb24c4cd0b4`.

In a disposable directory using authorized GitHub CLI access:

```sh
gh api repos/nulang-org/nulang/actions/artifacts/15996540889/zip > release.zip
printf '%s  release.zip\n' 941bd35eb4cec13117f4ca9f87f187c5093a48f1e7fdc3f75efb6fa0d2032bd8 | sha256sum -c
unzip -l release.zip
unzip release.zip
printf '%s  nulang\n' 961b37bd4adb06e9dc855b21e5877a08151d10a5fa292b727a14bbb24c4cd0b4 | sha256sum -c
chmod u+x nulang
./nulang --eval '40 + 2'
```

Expected runtime output: `42`. The older public v0.1.2 archive passed its
checksum but could not launch on the qualification host because of
`libpython3.12.so.1.0`; it was not used or modified. The CI artifact is not a
released or merge-approved baseline and has finite retention. Keep an immutable
verified copy locally; never publish the executable into this source repository.

The native tests use an isolated Xvfb display and the actual WebKitGTK engine.
They invoke a programmatic DOM click, a wrong action, a denied top-level
navigation and a CSP-denied data-URI iframe. Contract tests exercise the
canonical protocol and broker without native UI. Both lanes are required for
qualification; neither substitutes for independent review.
