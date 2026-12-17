# Quick Test Checklist: Project/Asset Integration

Run through this checklist to verify the project/asset system is working.

Use the setup and temporary directory from the [full procedure](manual-project-assets.md#prerequisites). Record the revision and the first unexpected result.

- [ ] [Welcome window](manual-project-assets.md#test-1-welcome-window) opens without a project or a Cancel button.
- [ ] Create a Sun and Sky project. Its `Content/Scenes/Main.vscene` opens saved.
- [ ] Import a PNG and a text file. The filters show them under Textures and Other respectively. The PNG has a `.vmeta` file on disk, hidden in the pane.
- [ ] Choose **File > Save Project**. Check for `.vibe/AssetDb/registry.bin`.
- [ ] Reopen the project. Verify that the PNG’s GUID is unchanged. Follow the [cleanup steps](manual-project-assets.md#cleanup).

## Pass/Fail

| Test | Status |
|------|--------|
| Welcome window | |
| Create Project | |
| Asset Discovery | |
| GUID Persistence | |
| Registry Cache | |

**Date:** ___________
**Tester:** ___________
**Build:** `git rev-parse --short HEAD`
