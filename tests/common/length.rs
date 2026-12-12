use std::convert::Infallible;

pub(super) struct Length(pub(super) usize);

impl tent::Sink for Length {
    type Error = Infallible;

    const COUNT: bool = true;

    fn put(&mut self, text: &str) -> Result<(), Self::Error> {
        self.0 += text.len();
        Ok(())
    }

    fn put_entity<const N: usize>(
        &mut self,
        _: &str,
        _: tent::Literal<'_, N>,
    ) -> Result<(), Self::Error> {
        self.0 += const { N - 1 };
        Ok(())
    }

    fn put_i32(&mut self, value: i32) -> Result<(), Self::Error> {
        self.0 += value.unsigned_abs().checked_ilog10().unwrap_or(0) as usize
            + 1
            + usize::from(value < 0);
        Ok(())
    }
}
