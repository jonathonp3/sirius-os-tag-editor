%global debug_package %{nil}

# Replaced by scripts/build-srpm.sh. The source tarball keeps the raw Cargo
# version; RPM Version must not contain a hyphen.
%global _mira_source_version @MIRA_VERSION@
%global _mira_rpm_version %(echo %{_mira_source_version} | tr '-' '.')

Name:           sirius-os-tag-editor
Version:        %{_mira_rpm_version}
Release:        1%{?dist}
Summary:        Audio tag and album art editor for Sirius OS
License:        MIT
URL:            https://github.com/jonathonp3/sirius-os-tag-editor
BuildArch:      x86_64

BuildRequires:  cargo
BuildRequires:  rust
BuildRequires:  gcc
BuildRequires:  gcc-c++
BuildRequires:  make
BuildRequires:  binutils
BuildRequires:  pkgconf-pkg-config
BuildRequires:  gtk4-devel
BuildRequires:  libadwaita-devel

Requires:       gtk4
Requires:       libadwaita

Source0:        sirius-os-tag-editor-%{_mira_source_version}.tar.gz
Source1:        sirius-os-tag-editor-%{_mira_source_version}-vendor.tar.xz

%description
Mira is the audio tag and album art editor for Sirius OS. It edits common
metadata fields, batch-edits shared values, manages embedded album art, finds
covers online, renames files from tag patterns, fills tags from filenames, and
checks metadata for problems.

This package installs the Mira binary, desktop entry, SVG and PNG icons,
AppStream metadata, license, and README.

%prep
%setup -q -n sirius-os-tag-editor-%{_mira_source_version}
tar -xJf %{SOURCE1}
mkdir -p .cargo
cat > .cargo/config.toml <<'EOF'
[source.crates-io]
replace-with = "vendored-sources"

[source.vendored-sources]
directory = "vendor"
EOF

%build
export CARGO_NET_OFFLINE=true
cargo build --release --locked --offline

%install
install -Dpm0755 target/release/mira %{buildroot}%{_bindir}/mira
install -Dpm0644 packaging/org.siriusos.Mira.desktop \
  %{buildroot}%{_datadir}/applications/org.siriusos.Mira.desktop
install -Dpm0644 packaging/org.siriusos.Mira.svg \
  %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/org.siriusos.Mira.svg
install -Dpm0644 packaging/org.siriusos.Mira.png \
  %{buildroot}%{_datadir}/icons/hicolor/256x256/apps/org.siriusos.Mira.png
install -Dpm0644 packaging/org.siriusos.Mira.metainfo.xml \
  %{buildroot}%{_datadir}/metainfo/org.siriusos.Mira.metainfo.xml

%post
update-desktop-database -q %{_datadir}/applications 2>/dev/null || :
gtk-update-icon-cache -q %{_datadir}/icons/hicolor 2>/dev/null || :
appstreamcli refresh-cache --force 2>/dev/null || :

%postun
update-desktop-database -q %{_datadir}/applications 2>/dev/null || :
gtk-update-icon-cache -q %{_datadir}/icons/hicolor 2>/dev/null || :
appstreamcli refresh-cache --force 2>/dev/null || :

%files
%{_bindir}/mira
%{_datadir}/applications/org.siriusos.Mira.desktop
%{_datadir}/icons/hicolor/scalable/apps/org.siriusos.Mira.svg
%{_datadir}/icons/hicolor/256x256/apps/org.siriusos.Mira.png
%{_datadir}/metainfo/org.siriusos.Mira.metainfo.xml
%license LICENSE
%doc README.md

%changelog
* Wed Dec 31 2026 Jonathon P <jonathon@sirius-os> - 0.1.3-1
- Add the initial COPR RPM for Wolf-OS.
- Build with vendored Cargo dependencies for offline COPR builds.
