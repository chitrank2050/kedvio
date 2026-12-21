//! Stops a child process together with everything it started.

use rustix::process::{Pid, Signal, kill_process_group};

/// Kills every process in the group led by `leader`, a child spawned with `process_group(0)`.
///
/// The signal goes straight to the kernel. Some versions of the external `kill` program read
/// `-KILL -<group>` as `-1`, which means every process the user owns.
///
/// Failure is ignored, because the group may already have exited.
pub(crate) fn kill(leader: u32) {
    if let Some(group) = group(leader) {
        let _ = kill_process_group(group, Signal::KILL);
    }
}

/// Returns the group to signal, or `None` for ids that mean more than one group.
///
/// To the kernel, group 0 is the caller's own group and group 1 is every process it may signal.
fn group(leader: u32) -> Option<Pid> {
    let leader = i32::try_from(leader).ok().filter(|id| *id > 1)?;
    Pid::from_raw(leader)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use std::os::unix::process::{CommandExt, ExitStatusExt};
    use std::process::{Child, Command, Stdio};
    use std::time::Duration;

    fn group_of_two() -> Child {
        Command::new("/bin/sh")
            .args(["-c", "sleep 30 & wait"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .process_group(0)
            .spawn()
            .unwrap()
    }

    #[test]
    fn ids_that_reach_beyond_one_group_are_refused() {
        assert!(group(0).is_none());
        assert!(group(1).is_none());
        assert!(group(u32::MAX).is_none());
        assert_eq!(group(4321).unwrap().as_raw_nonzero().get(), 4321);
    }

    #[test]
    fn only_the_named_group_is_killed() {
        let mut target = group_of_two();
        let mut bystander = group_of_two();
        // Wait until the child of the target has inherited its output.
        std::thread::sleep(Duration::from_millis(200));

        kill(target.id());

        let output = target.stdout.take().unwrap();
        let (sender, closed) = std::sync::mpsc::channel();
        std::thread::spawn(move || sender.send(std::io::read_to_string(output)));
        let descendant_gone = closed.recv_timeout(Duration::from_secs(5)).is_ok();
        let status = target.wait().unwrap();
        let bystander_running = bystander.try_wait().unwrap().is_none();
        kill(bystander.id());
        bystander.wait().unwrap();

        assert_eq!(status.signal(), Some(9));
        assert!(descendant_gone, "a child of the target survived");
        assert!(bystander_running, "an unrelated group was killed");
    }
}
