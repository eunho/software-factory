#!/bin/sh
# SDLC Software Factory installer.
set -eu

usage() {
  cat <<'EOF'
Install SDLC Software Factory (the `factory` binary).

Usage: ./install.sh [--no-setup]

  --no-setup   install the binary only; skip `factory setup`
  -h, --help   show this help

Environment:
  CARGO_HOME           Cargo home directory (default: ~/.cargo)
  CARGO_INSTALL_ROOT   Cargo install root (default: $CARGO_HOME)

The script builds the release binary, installs it with Cargo, adds the Cargo
bin directory to PATH when needed, and runs `factory setup`.
EOF
}

run_setup=1
for arg in "$@"; do
  case "$arg" in
    --no-setup)
      run_setup=0
      ;;
    -h | --help)
      usage
      exit 0
      ;;
    *)
      echo "install.sh: unknown option: $arg" >&2
      usage >&2
      exit 2
      ;;
  esac
done

script_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
cd "$script_dir"

if ! command -v cargo >/dev/null 2>&1; then
  echo "install.sh: cargo was not found on PATH." >&2
  echo "Install Rust with rustup, then run this script again:" >&2
  echo "  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh" >&2
  echo "  . \"\$HOME/.cargo/env\"" >&2
  exit 1
fi

install_root=${CARGO_INSTALL_ROOT:-${CARGO_HOME:-"$HOME/.cargo"}}
cargo_bin="$install_root/bin"

echo "Building and installing factory..."
cargo install --path "$script_dir" --locked --force

factory_bin="$cargo_bin/factory"
if [ ! -x "$factory_bin" ]; then
  echo "install.sh: installed binary not found at $factory_bin" >&2
  echo "Check where Cargo installs binaries (cargo install --list)." >&2
  exit 1
fi

case ":$PATH:" in
  *":$cargo_bin:"*) ;;
  *)
    export PATH="$cargo_bin:$PATH"
    shell_name=$(basename "${SHELL:-}")
    rc_file=""
    path_line="export PATH=\"$cargo_bin:\$PATH\""
    case "$shell_name" in
      zsh)
        rc_file="$HOME/.zshrc"
        ;;
      bash)
        if [ "$(uname -s)" = "Darwin" ] && [ -f "$HOME/.bash_profile" ]; then
          rc_file="$HOME/.bash_profile"
        else
          rc_file="$HOME/.bashrc"
        fi
        ;;
      fish)
        rc_file="${XDG_CONFIG_HOME:-"$HOME/.config"}/fish/config.fish"
        path_line="fish_add_path \"$cargo_bin\""
        ;;
    esac
    if [ -n "$rc_file" ]; then
      mkdir -p "$(dirname "$rc_file")"
      if ! grep -Fq "# Added by SDLC Software Factory installer" "$rc_file" 2>/dev/null; then
        {
          printf '\n# Added by SDLC Software Factory installer\n'
          printf '%s\n' "$path_line"
        } >>"$rc_file"
      fi
      echo "Added $cargo_bin to PATH in $rc_file."
      echo "Open a new terminal or run: . \"$rc_file\""
    else
      echo "Add this directory to your PATH: $cargo_bin"
      echo "  export PATH=\"$cargo_bin:\$PATH\""
    fi
    ;;
esac

"$factory_bin" --version

if [ "$run_setup" -eq 1 ]; then
  "$factory_bin" setup
fi

echo
echo "factory is installed at $factory_bin"
echo "Next steps:"
echo "  cd /path/to/your/repository"
echo "  factory init"
echo "  factory up"
