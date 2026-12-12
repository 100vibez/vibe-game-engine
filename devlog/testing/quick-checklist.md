# Quick Test Checklist: Project/Asset Integration

Run through this checklist to verify the project/asset system is working.

## Setup
```bash
cargo run --package vibe-editor
```

## Checklist

### No Project State
- [ ] Asset Browser shows "No project loaded" message
- [ ] No crash when no project is open

### Create Project
```bash
# After creating "QuickTest" project at ~/Projects/QuickTest
```
- [ ] Window title shows project name
- [ ] `~/Projects/QuickTest/QuickTest.vproject` exists
- [ ] `~/Projects/QuickTest/Content/` exists
- [ ] `~/Projects/QuickTest/.vibe/AssetDb/` exists

### Asset Discovery
```bash
# Add a test asset
echo "test" > ~/Projects/QuickTest/Content/test.txt  # Should be ignored
cp /path/to/image.png ~/Projects/QuickTest/Content/  # Use any PNG
```
- [ ] After refresh: Asset Browser shows `image.png`
- [ ] `image.png.vmeta` created next to it
- [ ] `test.txt` NOT shown (unknown type)

### GUID Persistence
```bash
# Note GUID before closing
cat ~/Projects/QuickTest/Content/image.png.vmeta | grep guid
```
- [ ] Close editor, reopen, open project
- [ ] Same GUID in vmeta file

### Registry Cache
- [ ] Save scene (Ctrl+S or File > Save)
- [ ] `~/Projects/QuickTest/.vibe/AssetDb/registry.bin` exists
- [ ] On reopen: "Loaded X cached assets" in console

### Cleanup
```bash
rm -rf ~/Projects/QuickTest
```

## Pass/Fail

| Test | Status |
|------|--------|
| No Project State | |
| Create Project | |
| Asset Discovery | |
| GUID Persistence | |
| Registry Cache | |

**Date:** ___________
**Tester:** ___________
**Build:** `git rev-parse --short HEAD`
