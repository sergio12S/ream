# musl 1.2.5 notices
The pinned Rust 1.100.1 compiler commit `20ddd01716a87c0fcf06ae4752d85a4abc15bcdf` builds musl 1.2.5 with security patches for its self-contained Linux-musl target: [Rust build script](https://github.com/rust-lang/rust/blob/20ddd01716a87c0fcf06ae4752d85a4abc15bcdf/src/ci/docker/scripts/musl-toolchain.sh).

The adjacent COPYRIGHT file is the unmodified upstream musl 1.2.5 notice retrieved through a public Git mirror at [commit 0784374d561435f7c787a555aeab8ede699ed298](https://github.com/ifduyue/musl/blob/0784374d561435f7c787a555aeab8ede699ed298/COPYRIGHT). The canonical project is [musl libc](https://musl.libc.org/). The mirror is not the canonical upstream host.

- Git blob: c1628e9ac84f927fe791124ec172fb61c760bb9b
- SHA-256: f9bc4423732350eb0b3f7ed7e91d530298476f8fec0c6c427a1c04ade22655af

The separate installed-package notices record the runner's distribution musl toolchain. The actual linked archive and startup objects are identified by the release link map, not merely by the installed package versions. Other runtime inputs require their own applicable notices.

## Additional possible static runtime inputs

- [LLVM libunwind 23.1.5 LICENSE.TXT](https://github.com/llvm/llvm-project/blob/llvmorg-23.1.5/libunwind/LICENSE.TXT), upstream version matching the compiler LLVM version, Git blob 1e3120621caeb62648745a42f7a9a25d1e2731ab, SHA-256 b5efebcaca80879234098e52d1725e6d9eb8fb96a19fce625d39184b705f7b6d. Match the actual Rust fork/runtime before claiming exact provenance.
- [GCC Runtime Library Exception 3.1](https://github.com/gcc-mirror/gcc/blob/releases/gcc-9.2.0/COPYING.RUNTIME), Git blob e1b3c69c179dfaff5744ea4bf853e6b0d90c9ef9, SHA-256 9d6b43ce4d8de0c878bf16b54d8e7a10d9bd42b75178153e3af6a815bdc90f74. This is the exception text, not proof of the actual GCC runtime package. The Rust notice bundle also provides GPL-3.0 and exception texts.
