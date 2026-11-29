# The notfl3/cargo-apk image (Android SDK and NDK) brought up to date:
# its Rust 1.79 and cargo-quad-apk 0.1.4 can't build Viper, which needs a
# newer Rust and a Cargo.lock v4 reader. Built by android/build-apk.sh.
FROM notfl3/cargo-apk
RUN rustup update stable && rustup default stable \
 && rustup target add aarch64-linux-android armv7-linux-androideabi
RUN cargo install --locked --git https://github.com/not-fl3/cargo-quad-apk cargo-quad-apk --force
# cargo-quad-apk master zips classes.dex into the APK with the zip tool.
RUN pacman -Sy --noconfirm --needed zip && pacman -Scc --noconfirm
