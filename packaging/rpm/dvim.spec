Name:           dvim
Version:        0.2.4
Release:        1%{?dist}
Summary:        A terminal text editor blending Vim and Emacs workflows

License:        MIT
URL:            https://github.com/aditya-nv-06/dvim
Source0:        %{url}/archive/refs/tags/v%{version}.tar.gz

BuildRequires:  cargo
BuildRequires:  rust
BuildRequires:  gcc

Recommends:     git

%description
Dvim is a fast, modular terminal editor blending Vim modal editing with Emacs
commands, built-in Tree-sitter highlighting, interactive LSP IntelliSense,
split panes, tabpages, and a background shell/server runner.

%prep
%autosetup -n %{name}-%{version}

%build
cargo build --release --locked

%install
install -Dm755 target/release/dvim %{buildroot}%{_bindir}/dvim
install -Dm644 README.md %{buildroot}%{_docdir}/%{name}/README.md
install -Dm644 LICENSE %{buildroot}%{_licensedir}/%{name}/LICENSE

%files
%license LICENSE
%doc README.md
%{_bindir}/dvim
