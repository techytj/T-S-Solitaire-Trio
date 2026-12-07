# Packs the staged install tree made by packaging/build-linux.sh into an rpm.
%global debug_package %{nil}
%global __strip /bin/true
%global _build_id_links none

Name:           aurora-solitaire
Version:        %{app_version}
Release:        1
Summary:        Klondike, Pyramid and TriPeaks solitaire
License:        MIT
URL:            https://github.com/techytj/T-S-Solitaire-Trio
BuildArch:      x86_64
# The window, OpenGL and Wayland libraries are opened at run time, so list them by hand.
Requires:       libasound.so.2()(64bit)
Requires:       libGL.so.1()(64bit)
Requires:       libX11.so.6()(64bit)
Requires:       libXi.so.6()(64bit)
Recommends:     libEGL.so.1()(64bit)
Recommends:     libwayland-client.so.0()(64bit)
Recommends:     libwayland-egl.so.1()(64bit)
Requires:       libxkbcommon.so.0()(64bit)

%description
Three classic solitaire games with daily challenges, achievements,
three difficulty levels, original card art and synthesised sound.
Native app written in Rust.

%install
mkdir -p %{buildroot}
cp -a %{stage_dir}/. %{buildroot}/

%post
update-desktop-database %{_datadir}/applications >/dev/null 2>&1 || :
touch --no-create %{_datadir}/icons/hicolor >/dev/null 2>&1 || :

%postun
update-desktop-database %{_datadir}/applications >/dev/null 2>&1 || :

%files
%{_bindir}/aurora-solitaire
%{_datadir}/applications/aurora-solitaire.desktop
%{_datadir}/icons/hicolor/*/apps/aurora-solitaire.*
%{_datadir}/metainfo/io.github.techytj.AuroraSolitaire.metainfo.xml
%{_datadir}/doc/aurora-solitaire
