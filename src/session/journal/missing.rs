pub enum Journal {}

impl Journal {
    pub fn record(&self, _: &[u8]) -> Option<u64> {
        match *self {}
    }

    pub fn settle(&self, _: u64, _: &[u8]) {
        match *self {}
    }

    pub fn fed(&self) -> u64 {
        match *self {}
    }

    pub fn set_fed(&self, _: u64) {
        match *self {}
    }

    pub fn set_recording(&self, _: bool) {
        match *self {}
    }
}
