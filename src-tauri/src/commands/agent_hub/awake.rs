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
        Awake(self)
    }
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
