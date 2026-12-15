use std::fmt;
use sunsnake::Host;

#[derive(Default)]
pub struct Mock {
    pub out: String,
}

impl fmt::Write for Mock {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.out.push_str(s);
        Ok(())
    }
}

impl Host for Mock {
    fn read_line(&mut self, _: &mut [u8]) -> Option<usize> {
        None
    }

    fn now_ms(&self) -> u32 {
        0
    }
}
