{ pkgs ? import <nixpkgs> {} }:

pkgs.rustPlatform.buildRustPackage rec {
  pname = "dvim";
  version = "0.1.0";

  src = pkgs.lib.cleanSource ../..;

  cargoLock = {
    lockFile = ../../Cargo.lock;
  };

  meta = with pkgs.lib; {
    description = "Terminal text editor blending Vim and Emacs workflows";
    homepage = "https://github.com/aditya-nv-06/dvim";
    license = licenses.mit;
    mainProgram = "dvim";
  };
}
