class Dvim < Formula
  desc "Terminal text editor blending Vim and Emacs workflows"
  homepage "https://github.com/aditya-nv-06/dvim"
  url "https://github.com/aditya-nv-06/dvim/archive/refs/tags/v0.1.0.tar.gz"
  license "MIT"

  depends_on "rust" => :build

  def install
    system "cargo", "install", *std_cargo_args
  end

  test do
    assert_path_exists bin/"dvim"
  end
end
