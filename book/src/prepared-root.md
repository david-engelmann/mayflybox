# Prepared Root Layout

Before invoking the user task on Linux (`x86_64` or `aarch64`), PID 1 init constructs an isolated root filesystem beneath the canonicalized `--root` directory and enters it via `pivot_root` with the host tree detached behind `/.oldroot`.

## Mounted trees inside the sandbox

| Path | Backing | Mode | Notes |
| --- | --- | --- | --- |
| `/usr`, `/etc`, `/bin`, `/sbin`, `/lib`, `/lib64` | Host read-only bind + `MOUNT_ATTR_RDONLY` | Read-only | Mirrors host merged layout without write access |
| `/work` | Dedicated `tmpfs` | `0755` | Initial working directory, vanishes on exit |
| `/tmp` | Dedicated `tmpfs` | `01777` | Private scratch space distinct from `/work` |
| `/dev/*` | Single-file device binds | Standard device nodes | Bound individually cleanly inside namespace |
| `/proc` | Fresh `proc` mount or empty dir | Kernel dependent | Recorded accurately in `proc_mounted` |

## Capability drop and hostname

Before `exec`, the forked child drops all bounding, permitted, and effective Linux capabilities (`CAP_SYS_CHROOT`, `CAP_SYS_ADMIN`, and every other bit cleared) and sees the in-sandbox hostname `mayfly` (`MF-10`).
