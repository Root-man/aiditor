//! Laid out by rustfmt; the indentation tests strip and restore it.

use std::{
    collections::BTreeMap,
    fmt::{self, Debug},
};

/// A type.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, Deserialize,
)]
pub struct Point<T>
where
    T: Debug,
{
    /// Across.
    #[serde(default)]
    pub x: T,

    pub y: T,
}

struct Pair(
    /// The first.
    u32,
    u32,
);

enum Shape {
    Dot,
    // Two corners.
    Line {
        from: Point<u32>,
        to: Point<u32>,
    },
    Polygon {
        corners: Vec<Point<u32>>,
        filled: bool,
    },
}

const NAMES: [&str; 2] = [
    "a name long enough that the array takes a line for each of its names",
    "another name long enough that the array takes a line for each name",
];

trait Draw: Debug {
    type Out;

    fn draw(&self, at: &Point<u32>) -> Self::Out;
}

impl<T> Point<T>
where
    T: Debug + Default,
{
    fn long_name_with_arguments<'a, F>(
        &'a self,
        mut callback: F,
        table: &BTreeMap<String, Vec<u32>>,
    ) -> Result<(), fmt::Error>
    where
        F: FnMut(&'a T) -> bool,
    {
        if callback(&self.x) {
            return Err(fmt::Error);
        } else if table.is_empty()
            && !callback(&self.y)
            && table
                .values()
                .flatten()
                .any(|n| *n > 1_000_000_000 && *n < 2_000_000_000)
        {
            println!("neither");
        } else {
            // Nothing to do.
        }
        Ok(())
    }
}

fn expressions(input: Option<&str>, shapes: Vec<Shape>) -> Option<usize> {
    let Some(text) = input else {
        return None;
    };
    let Some(first) = text
        .split_whitespace()
        .filter(|word| word.len() > 3)
        .find(|word| word.starts_with("something"))
    else {
        return None;
    };
    let a_long_name_for_a_number_of_things =
        first.len() * 1_000_000 + text.len() * 1_000 + shapes.len() + 1;
    let total = shapes
        .iter()
        // The dots don't count.
        .map(|shape| match shape {
            Shape::Dot => 0,
            Shape::Line { from, .. } if from.x > 0 => 1,
            #[cfg(unix)]
            Shape::Line { .. } => 2,
            Shape::Polygon {
                corners,
                filled: true,
            } => {
                let count = corners.len();
                count + 1
            }
            Shape::Polygon { corners, .. } => corners
                .iter()
                .map(|corner| corner.x as usize)
                .sum::<usize>(),
        })
        .sum::<usize>();
    let kind = match first.chars().next() {
        Some('a') | Some('b') | Some('c') | Some('d') | Some('e') | Some('f') | Some('g')
        | Some('h') => 1,
        _ => 2,
    };
    let point = Point {
        x: {
            let x = total;
            x + kind
        },
        y: a_long_name_for_a_number_of_things,
    };
    let sum = point.x
        + a_long_name_for_a_number_of_things
        + a_long_name_for_a_number_of_things * kind
        + a_long_name_for_a_number_of_things;
    match input {
        Some(_) => {}
        None => {
            unreachable!()
        }
    }
    .clone();
    let message = "a string over
  two lines";
    assert!(
        message.len() > 3
            && message
                .chars()
                .all(|c| c.is_ascii_alphabetic() || c.is_ascii_whitespace()),
        "the message: {message}"
    );
    std::thread::spawn(move || {
        loop {
            {
                break;
            }
        }
    });
    #[cfg(test)]
    {
        eprintln!("{sum}");
    }
    (sum > 0).then_some(sum)
}

macro_rules! twice {
    ($e:expr) => {
        $e;
        $e
    };
}

#[cfg(test)]
mod tests {
    #[test]
    fn it_works() {
        assert_eq!(1 + 1, 2);
    }
}
