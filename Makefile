.PHONY: help msix msix-install

help:
	@echo "QCBuddy Windows packaging: make msix or make msix-install"
	@echo "Archived Swift app: make -C archive build"

# Windows only (GNU make on Windows, e.g. `winget install ezwinports.make`):
# build QC Buddy and package it as an MSIX for the Microsoft Store, in
# windows/app/src-tauri/target/msix. See windows/RELEASING.md.
msix:
	powershell -NoProfile -ExecutionPolicy Bypass -File windows/app/scripts/package-msix.ps1 -Build

# Windows only: build the MSIX, then install it unsigned on this PC by
# registering its staged folder (needs Developer Mode; double-clicking the
# unsigned .msix fails with 0x800B010A). Uninstall the GitHub copy first, or
# both run side by side with separate settings.
msix-install: msix
	powershell -NoProfile -ExecutionPolicy Bypass -Command "Add-AppxPackage -Register '$(CURDIR)/windows/app/src-tauri/target/msix/msix/AppxManifest.xml' -ForceApplicationShutdown -ForceUpdateFromAnyVersion"
