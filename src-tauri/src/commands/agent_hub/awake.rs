use super::*;

/// Counts the turns that asked for the computer to stay awake.
pub(super) struct Keeper {
    turns: Mutex<usize>,
    tell: fn(bool),
}
pub(super) struct Awake(&'static Keeper);
impl Keeper {
    const fn new(tell: fn(bool)) -> Self {
        Self { turns: Mutex::new(0), tell }
    }
    fn hold(&'static self) -> Awake {
        let mut turns = self.turns.lock().unwrap_or_else(|e| e.into_inner());
        *turns += 1;
        if *turns == 1 { (self.tell)(true); }
        Awake(self)
    }
}
impl Drop for Awake {
    fn drop(&mut self) {
        let mut turns = self.0.turns.lock().unwrap_or_else(|e| e.into_inner());
        *turns -= 1;
        if *turns == 0 { (self.0.tell)(false); }
    }
}
/// While the answer is held the computer does not fall asleep by itself. The screen still may turn off.
pub(super) fn hold() -> Awake {
    static KEEPER: Keeper = Keeper::new(ask);
    KEEPER.hold()
}
/// Windows remembers the wish per thread, so one thread of its own asks and takes it back.
fn ask(on: bool) {
    static THREAD: LazyLock<std::sync::mpsc::Sender<bool>> = LazyLock::new(|| {
        let (tell, told) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            use windows::Win32::System::Power::{SetThreadExecutionState, ES_CONTINUOUS, ES_SYSTEM_REQUIRED};
            for on in told {
                unsafe { SetThreadExecutionState(if on { ES_CONTINUOUS | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS }) };
            }
        });
        tell
    });
    let _ = THREAD.send(on);
}

#[cfg(test)]
mod tests {
    use super::*;
    static SAID: Mutex<Vec<bool>> = Mutex::new(Vec::new());
    static KEEPER: Keeper = Keeper::new(|on| SAID.lock().unwrap().push(on));

    #[test]
    fn the_computer_stays_awake_from_the_first_turn_to_the_last() {
        let first = KEEPER.hold();
        let second = KEEPER.hold();
        drop(first);
        assert_eq!(*SAID.lock().unwrap(), [true]);
        drop(second);
        assert_eq!(*SAID.lock().unwrap(), [true, false]);
        drop(KEEPER.hold());
        assert_eq!(*SAID.lock().unwrap(), [true, false, true, false]);
    }
}
