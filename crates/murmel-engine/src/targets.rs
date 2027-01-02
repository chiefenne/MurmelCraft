//! What a clip plane or a cutout cuts (plan "Geometries, transparency
//! and surface values", stage 5; card 5 of 2026-12-01): everything (the
//! default, as before), the geometries, the results, or a list of items
//! ticked one by one.
//!
//! The geometries are the case's (`geometry:case`) and those added
//! beside it (`geometry:<n>`); the results are the slices, iso-surfaces,
//! surface values, datum surfaces, arrows, streamlines, parcels and
//! devices. A list is a
//! set of bits, one per item that can be cut, so a plane stays a plain
//! value (`Copy`); it reads and writes the items' ids.

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::datum::MAX_DATUMS;
use crate::display::Item;
use crate::extract::{MAX_ISOS, MAX_SLICES};
use crate::geometry::MAX_ADDED;
use crate::stream::MAX_STREAMS;
use crate::surface_values::MAX_SURFACES;

/// What a clip plane or a cutout cuts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Targets {
    /// The geometries and the results.
    #[default]
    All,
    /// The case's geometry and the added ones.
    Geometry,
    /// What the fields draw.
    Results,
    /// The items named.
    Items(ItemSet),
}

impl Targets {
    pub fn is_all(&self) -> bool {
        *self == Targets::All
    }

    /// Whether `item` is cut.
    pub fn cuts(&self, item: Item) -> bool {
        match self {
            Targets::All => is_geometry(item) || is_result(item),
            Targets::Geometry => is_geometry(item),
            Targets::Results => is_result(item),
            Targets::Items(set) => set.contains(item),
        }
    }

    /// Whether any geometry is cut, and any result: what the renderer can
    /// tell apart (a list counts for the kinds it names).
    pub fn kinds(&self) -> (bool, bool) {
        match self {
            Targets::All => (true, true),
            Targets::Geometry => (true, false),
            Targets::Results => (false, true),
            Targets::Items(set) => (
                set.items().into_iter().any(is_geometry),
                set.items().into_iter().any(is_result),
            ),
        }
    }

    /// The short name the tree shows: all, geometry, results, or how
    /// many items.
    pub fn key(&self) -> &'static str {
        match self {
            Targets::All => "all",
            Targets::Geometry => "geometry",
            Targets::Results => "results",
            Targets::Items(_) => "items",
        }
    }
}

/// The targets as text: all, geometry, results, or the ids listed.
pub fn text(t: &Targets) -> String {
    match t {
        Targets::Items(set) => set
            .items()
            .into_iter()
            .map(id)
            .collect::<Vec<_>>()
            .join(", "),
        other => other.key().to_string(),
    }
}

/// Whether `item` is a geometry.
pub fn is_geometry(item: Item) -> bool {
    matches!(item, Item::Mesh | Item::Geometry(_))
}

/// Whether `item` is a result a plane can cut.
pub fn is_result(item: Item) -> bool {
    matches!(
        item,
        Item::Slice(_)
            | Item::Iso(_)
            | Item::Surface(_)
            | Item::Datum(_)
            | Item::Arrows
            | Item::Stream(_)
            | Item::Parcels
            | Item::Devices
            | Item::Liquid
            | Item::Gas
    )
}

/// A set of items that can be cut, one bit each.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ItemSet(pub u128);

// Where each kind's bits start.
const CASE: u32 = 0;
const ADDED: u32 = CASE + 1;
const SLICES: u32 = ADDED + MAX_ADDED as u32;
const ISOS: u32 = SLICES + MAX_SLICES as u32;
const SURFACES: u32 = ISOS + MAX_ISOS as u32;
const STREAMS: u32 = SURFACES + MAX_SURFACES as u32;
const DATUMS: u32 = STREAMS + MAX_STREAMS as u32;
const ARROWS: u32 = DATUMS + MAX_DATUMS as u32;
const PARCELS: u32 = ARROWS + 1;
const DEVICES: u32 = PARCELS + 1;
const LIQUID: u32 = DEVICES + 1;
const GAS: u32 = LIQUID + 1;
const _: () = assert!(GAS < u128::BITS);

fn bit(item: Item) -> Option<u32> {
    let within = |k: u32, start: u32, n: usize| ((k as usize) < n).then_some(start + k);
    match item {
        Item::Mesh => Some(CASE),
        Item::Geometry(k) => within(k, ADDED, MAX_ADDED),
        Item::Slice(k) => within(k, SLICES, MAX_SLICES),
        Item::Iso(k) => within(k, ISOS, MAX_ISOS),
        Item::Surface(k) => within(k, SURFACES, MAX_SURFACES),
        Item::Stream(k) => within(k, STREAMS, MAX_STREAMS),
        Item::Datum(k) => within(k, DATUMS, MAX_DATUMS),
        Item::Arrows => Some(ARROWS),
        Item::Parcels => Some(PARCELS),
        Item::Devices => Some(DEVICES),
        Item::Liquid => Some(LIQUID),
        Item::Gas => Some(GAS),
        _ => None,
    }
}

fn item_of(b: u32) -> Option<Item> {
    let k = |start: u32| b - start;
    Some(match b {
        CASE => Item::Mesh,
        b if b < SLICES => Item::Geometry(k(ADDED)),
        b if b < ISOS => Item::Slice(k(SLICES)),
        b if b < SURFACES => Item::Iso(k(ISOS)),
        b if b < STREAMS => Item::Surface(k(SURFACES)),
        b if b < DATUMS => Item::Stream(k(STREAMS)),
        b if b < ARROWS => Item::Datum(k(DATUMS)),
        ARROWS => Item::Arrows,
        PARCELS => Item::Parcels,
        DEVICES => Item::Devices,
        LIQUID => Item::Liquid,
        GAS => Item::Gas,
        _ => return None,
    })
}

impl ItemSet {
    /// The set of `items` that can be cut; `None` names the first that
    /// cannot.
    pub fn of(items: &[Item]) -> Result<ItemSet, Item> {
        let mut s = ItemSet::default();
        for &i in items {
            if !s.insert(i) {
                return Err(i);
            }
        }
        Ok(s)
    }

    pub fn contains(&self, item: Item) -> bool {
        bit(item).is_some_and(|b| self.0 >> b & 1 == 1)
    }

    /// Add `item`; false when it cannot be cut.
    pub fn insert(&mut self, item: Item) -> bool {
        match bit(item) {
            Some(b) => {
                self.0 |= 1 << b;
                true
            }
            None => false,
        }
    }

    pub fn remove(&mut self, item: Item) {
        if let Some(b) = bit(item) {
            self.0 &= !(1 << b);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.0 == 0
    }

    /// The items, in the order of their kinds.
    pub fn items(&self) -> Vec<Item> {
        (0..u128::BITS)
            .filter(|b| self.0 >> b & 1 == 1)
            .filter_map(item_of)
            .collect()
    }
}

/// The id of an item a plane can cut, without the mesh (the case's
/// geometry is `geometry:case`).
pub fn id(item: Item) -> String {
    match item {
        Item::Mesh => format!("geometry:{}", crate::geometry::CASE),
        Item::Geometry(k) => format!("geometry:{}", k + 1),
        Item::Slice(k) => format!("slice:{}", k + 1),
        Item::Iso(k) => format!("iso:{}", k + 1),
        Item::Surface(k) => format!("surface:{}", k + 1),
        Item::Stream(k) => format!("stream:{}", k + 1),
        Item::Datum(k) => format!("datum:{}", k + 1),
        Item::Arrows => "arrows".into(),
        Item::Parcels => "parcels".into(),
        Item::Devices => "devices".into(),
        Item::Liquid => crate::liquid::LIQUID.into(),
        Item::Gas => crate::gas::GAS.into(),
        _ => String::new(),
    }
}

/// The item `id` names, if a plane can cut it (`mesh` is the case's
/// geometry too).
pub fn parse(id: &str) -> Option<Item> {
    let item = match id {
        "mesh" => Item::Mesh,
        "arrows" => Item::Arrows,
        "parcels" => Item::Parcels,
        "devices" => Item::Devices,
        crate::liquid::LIQUID => Item::Liquid,
        crate::gas::GAS => Item::Gas,
        _ => {
            let (area, n) = id.split_once(':')?;
            if area == "geometry" && n == crate::geometry::CASE {
                Item::Mesh
            } else {
                let k = n.parse::<u32>().ok().filter(|&n| n >= 1)? - 1;
                match area {
                    "geometry" => Item::Geometry(k),
                    "slice" => Item::Slice(k),
                    "iso" => Item::Iso(k),
                    "surface" => Item::Surface(k),
                    "stream" => Item::Stream(k),
                    "datum" => Item::Datum(k),
                    _ => return None,
                }
            }
        }
    };
    bit(item).map(|_| item)
}

impl Serialize for ItemSet {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let ids: Vec<String> = self.items().into_iter().map(id).collect();
        ids.serialize(s)
    }
}

impl<'de> Deserialize<'de> for ItemSet {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let ids = Vec::<String>::deserialize(d)?;
        let mut set = ItemSet::default();
        for i in &ids {
            let item = parse(i).ok_or_else(|| D::Error::custom(format!("cannot cut {i}")))?;
            set.insert(item);
        }
        Ok(set)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: every item a plane can cut has a bit of its own that
    /// reads back as the same item and id, and a list reads and writes as
    /// its ids; All, Geometry and Results cut what their names say. Breaks
    /// if two kinds share bits or an id no longer parses.
    #[test]
    fn targets_name_what_they_cut() {
        let mut all = Vec::new();
        all.push(Item::Mesh);
        all.extend((0..MAX_ADDED as u32).map(Item::Geometry));
        all.extend((0..MAX_SLICES as u32).map(Item::Slice));
        all.extend((0..MAX_ISOS as u32).map(Item::Iso));
        all.extend((0..MAX_SURFACES as u32).map(Item::Surface));
        all.extend((0..MAX_STREAMS as u32).map(Item::Stream));
        all.extend((0..MAX_DATUMS as u32).map(Item::Datum));
        all.extend([
            Item::Arrows,
            Item::Parcels,
            Item::Devices,
            Item::Liquid,
            Item::Gas,
        ]);
        let set = ItemSet::of(&all).unwrap();
        assert_eq!(set.items(), all);
        for &i in &all {
            assert_eq!(parse(&id(i)), Some(i), "{}", id(i));
        }
        assert_eq!(ItemSet::of(&[Item::Clip(0)]), Err(Item::Clip(0)));
        assert_eq!(parse("slice:9"), None, "beyond the most slices");
        let t = Targets::Items(ItemSet::of(&[Item::Mesh, Item::Iso(1)]).unwrap());
        let s = serde_json::to_string(&t).unwrap();
        assert_eq!(s, r#"{"items":["geometry:case","iso:2"]}"#);
        assert_eq!(serde_json::from_str::<Targets>(&s).unwrap(), t);
        assert!(t.cuts(Item::Iso(1)) && !t.cuts(Item::Iso(0)));
        assert_eq!(t.kinds(), (true, true));
        assert!(
            Targets::Geometry.cuts(Item::Geometry(3)) && !Targets::Geometry.cuts(Item::Slice(0))
        );
        assert!(Targets::Results.cuts(Item::Surface(0)) && !Targets::Results.cuts(Item::Mesh));
        assert!(Targets::All.cuts(Item::Parcels) && !Targets::All.cuts(Item::Clip(0)));
        assert_eq!(
            serde_json::to_string(&Targets::Results).unwrap(),
            r#""results""#
        );
    }
}
