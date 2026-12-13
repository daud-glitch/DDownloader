# Optional standalone DPlayer integration (Windows)
Official page: https://www.ddownloader.tech/dplayer

The standalone player is independent of DDownloader's embedded torrent player. The setup offers an unchecked task: with no reviewed DPlayer asset it opens the official page only. With a reviewed signed DPlayer installer and trusted publisher certificate thumbprint, the build script pins the exact SHA-256. The interactive installer downloads that exact version from the official site, checks its hash, and installs it as the original user with the desktop shortcut selected. Silent updates do not install DPlayer. A DPlayer failure does not fail DDownloader installation. No public deployment or signing is implied.

Build parameters: -DPlayerVersion X.Y.Z -DPlayerReviewedInstaller PATH -DPlayerPublisherThumbprint TRUSTED_CERTIFICATE_THUMBPRINT. Verify the public hosted file is byte-for-byte identical before publishing DDownloader. Never supply a thumbprint from an untrusted download. Test normal setup, admin setup, declined task, offline/hash mismatch, silent update, and existing DPlayer installation. Keep the standalone integration off until DPlayer release gates have passed.
