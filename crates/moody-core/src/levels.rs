//! Evening out item levels (D-11): each selected item's loudness is measured from its
//! file's loudness steps, as it is heard (its gain line and fades included, its gain not), the median of
//! them is the target, and each item's gain moves towards it by the strength asked for.
//! Measured as BS.1770 measures a programme, gated, so the pauses in a line of scratch
//! vocal do not count; an item under 400 ms is the mean of all of it.

use crate::Error;
use crate::actions::{ActionDef, TIMELINE, edit};
use crate::args::{Args, Param};
use crate::session::{Session, Txn};
use moody_analysis::Analysis;
use moody_dsp::loudness::NONE;
use moody_model::{Item, Op};

/// The loudness of `item` as heard before its gain, LUFS: `NONE` when it is silent or not
/// audio. `analysis` is its source's.
pub fn loudness(analysis: &Analysis, item: &Item) -> f64 {
    let Some(offset) = item.offset() else { return NONE };
    let rate = analysis.rate as f64;
    let (fade_in, fade_out) = (item.fade_in, item.fade_out);
    let heard = |frame: f64| {
        let s = frame / rate - offset;
        // Seconds into the item at which the step is heard.
        let x = if item.reversed { item.len - s } else { s }.clamp(0.0, item.len);
        // The gain line plays before the gain, so it is part of what is heard.
        let mut gain = item.gain_line.gain_at(frame / rate) as f64;
        if fade_in.len > 0.0 && x < fade_in.len {
            gain *= fade_in.gain(x / fade_in.len);
        }
        if fade_out.len > 0.0 && item.len - x < fade_out.len {
            gain *= fade_out.gain((item.len - x) / fade_out.len);
        }
        gain
    };
    analysis.levels.loudness(offset * rate, (offset + item.len) * rate, heard)
}

impl Session {
    /// The loudness of `item` as heard before its gain, LUFS; `None` while its file has not
    /// been measured.
    pub fn loudness(&self, item: &Item) -> Option<f64> {
        Some(loudness(self.analysis(item.source()?)?, item))
    }
}

pub(crate) fn actions() -> Vec<ActionDef> {
    const STRENGTH: &[Param] = &[Param::num(
        "strength",
        "How far each item's gain moves towards the median loudness, %: 100 makes them all as loud",
        Some(100.0),
    )];
    vec![edit("item.even_out_levels", "Even out item levels", TIMELINE, STRENGTH, two_items, even_out)]
}

fn two_items(s: &Session) -> bool {
    s.view().selection.items.len() >= 2
}

fn even_out(t: &mut Txn, args: &Args) -> Result<(), Error> {
    let strength = args.num("strength");
    if !(0.0..=100.0).contains(&strength) {
        return Err(Error::Refused("a strength is from 0 to 100 %".into()));
    }
    let items: Vec<Item> = t.selected_items().into_iter().map(|p| p.item).filter(|i| i.source().is_some()).collect();
    let waiting = items.iter().filter(|i| i.source().is_some_and(|s| !t.analysis.contains_key(&s))).count();
    if waiting > 0 {
        return Err(Error::Refused(format!("the levels of {waiting} of the items are still being measured")));
    }
    // As heard, gain included; silent items have no level to move to.
    let heard: Vec<(Item, f64)> = items
        .into_iter()
        .filter_map(|i| {
            let l = loudness(&t.analysis[&i.source()?], &i);
            l.is_finite().then(|| (i.clone(), l + i.gain_db))
        })
        .collect();
    if heard.len() < 2 {
        return Err(Error::Refused("evening out needs two or more selected audio items with sound in them".into()));
    }
    let mut levels: Vec<f64> = heard.iter().map(|(_, l)| *l).collect();
    levels.sort_by(f64::total_cmp);
    let n = levels.len();
    let target = if n % 2 == 1 { levels[n / 2] } else { (levels[n / 2 - 1] + levels[n / 2]) * 0.5 };
    for (item, level) in heard {
        let gain_db = item.gain_db + (target - level) * strength / 100.0;
        if (gain_db - item.gain_db).abs() > 1e-9 {
            t.apply(Op::SetItem(Item { gain_db, ..item }))?;
        }
    }
    Ok(())
}
