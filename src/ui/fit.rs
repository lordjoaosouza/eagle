pub const WIDTH: f64 = 480.0;

const ROUNDING: f64 = 1.0;

#[derive(Default)]
pub struct Fit {
    needed: Option<f64>,
    refused: Option<f64>,
}

impl Fit {
    pub fn new_height(&mut self, now: f64, needed: f64) -> Option<f64> {
        let before = self.needed.replace(needed);
        if before == Some(needed) {
            let is_short = now + ROUNDING < needed;
            let is_news = is_short && self.refused.replace(now) != Some(now);
            return is_news.then_some(needed);
        }
        self.refused = None;
        let was_enlarged = before.is_some_and(|b| now > b + ROUNDING);
        Some(if was_enlarged {
            now.max(needed)
        } else {
            needed
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_with_the_height_of_the_content() {
        assert_eq!(Fit::default().new_height(700.0, 520.0), Some(520.0));
        assert_eq!(Fit::default().new_height(700.0, 810.0), Some(810.0));
    }

    #[test]
    fn follows_the_content_until_someone_enlarges_it() {
        let mut fit = Fit::default();
        fit.new_height(700.0, 520.0);
        assert_eq!(fit.new_height(520.0, 520.0), None);
        assert_eq!(fit.new_height(520.0, 576.0), Some(576.0));
        assert_eq!(fit.new_height(576.0, 520.0), Some(520.0));
        assert_eq!(fit.new_height(900.0, 576.0), Some(900.0));
        assert_eq!(fit.new_height(900.0, 950.0), Some(950.0));
    }

    #[test]
    fn asks_again_only_once_for_each_height_that_is_too_short() {
        let mut fit = Fit::default();
        fit.new_height(420.0, 581.0);
        assert_eq!(fit.new_height(546.0, 581.0), Some(581.0));
        assert_eq!(fit.new_height(546.0, 581.0), None);
        assert_eq!(fit.new_height(500.0, 581.0), Some(581.0));
        assert_eq!(fit.new_height(581.0, 581.0), None);
    }
}
