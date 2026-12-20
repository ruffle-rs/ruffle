#!/bin/sh

set -eu

ARCH=$(uname -m)
VERSION=$(date +%Y_%m_%d)
export ARCH VERSION

SHARUN="https://raw.githubusercontent.com/pkgforge-dev/Anylinux-AppImages/refs/heads/main/useful-tools/quick-sharun.sh"

export OUTPATH=./dist
export OUTNAME="ruffle-nightly-${VERSION}-linux-${ARCH}.AppImage"

export ADD_HOOKS="self-updater.bg.hook"
#export UPINFO="gh-releases-zsync|${GITHUB_REPOSITORY%/*}|${GITHUB_REPOSITORY#*/}|latest|*$ARCH.AppImage.zsync"
export ICON=/usr/share/icons/hicolor/scalable/apps/ruffle.svg
export DESKTOP=/usr/share/applications/ruffle.desktop
export DEPLOY_OPENGL=1
export DEPLOY_VULKAN=1

#Remove leftovers
rm -rf AppDir dist

# ADD LIBRARIES
wget --retry-connrefused --tries=30 "$SHARUN" -O ./quick-sharun

chmod +x ./quick-sharun

# Deploy dependencies
./quick-sharun \
	/usr/bin/ruffle

# Turn AppDir into AppImage
./quick-sharun --make-appimage
