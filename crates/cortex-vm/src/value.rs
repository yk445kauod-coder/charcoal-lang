use std::any::Any;
use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::hash::{BuildHasher, Hasher};
use std::ops::{Deref, DerefMut};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Obj(ObjId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ObjId(pub u32);

#[derive(Clone, Debug, PartialEq)]
pub enum Object {
    Str(String),
    List(Vec<Value>),
    Dict(DictValue),
    Set(DictValue),
    Function(FunctionValue),
    Closure(ClosureValue),
    Cell(Value),
    Class(ClassValue),
    Instance(InstanceValue),
    BoundMethod(BoundMethodValue),
    UnboundMethod(UnboundMethodValue),
    Future(FutureValue),
    Native(NativeValue),
    Decimal(DecimalValue),
}

/// Opaque host value. `data` is downcast by the native function that created
/// it; the VM only needs identity, cloning and GC marking.
#[derive(Clone)]
pub struct NativeValue {
    kind: &'static str,
    data: Rc<dyn Any>,
}

impl NativeValue {
    pub fn new<T: Any>(kind: &'static str, value: T) -> Self {
        Self {
            kind,
            data: Rc::new(value),
        }
    }

    pub fn kind(&self) -> &'static str {
        self.kind
    }

    pub fn downcast_ref<T: Any>(&self) -> Option<&T> {
        self.data.downcast_ref()
    }
}

impl fmt::Debug for NativeValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "<native {}>", self.kind)
    }
}

impl PartialEq for NativeValue {
    fn eq(&self, other: &Self) -> bool {
        self.kind == other.kind && Rc::ptr_eq(&self.data, &other.data)
    }
}

/// Exact base-10 number: `minor` units of `10^-scale`.
///
/// Scale is capped at 18 digits, which keeps every aligned operation inside
/// `i128` before the result is checked back into `i64`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecimalValue {
    pub minor: i64,
    pub scale: u8,
}

const MAX_DECIMAL_SCALE: u8 = 18;

impl DecimalValue {
    pub fn new(minor: i64, scale: u8) -> Option<Self> {
        (scale <= MAX_DECIMAL_SCALE).then_some(Self { minor, scale })
    }

    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let (negative, rest) = match text.as_bytes().first() {
            Some(b'-') => (true, &text[1..]),
            Some(b'+') => (false, &text[1..]),
            _ => (false, text),
        };
        let mut parts = rest.split('.');
        let integer = parts.next()?;
        let fraction = parts.next().unwrap_or("");
        if parts.next().is_some()
            || (integer.is_empty() && fraction.is_empty())
            || !integer.bytes().all(|byte| byte.is_ascii_digit())
            || !fraction.bytes().all(|byte| byte.is_ascii_digit())
        {
            return None;
        }
        if fraction.len() > MAX_DECIMAL_SCALE as usize {
            return None;
        }
        let digits = format!("{integer}{fraction}");
        let mut minor: i128 = digits.parse().ok()?;
        if negative {
            minor = -minor;
        }
        let minor = i64::try_from(minor).ok()?;
        Self::new(minor, fraction.len() as u8)
    }

    pub fn from_f64(value: f64) -> Option<Self> {
        if !value.is_finite() {
            return None;
        }
        let mut text = format!("{value:.12}");
        while text.ends_with('0') {
            text.pop();
        }
        if text.ends_with('.') {
            text.pop();
        }
        Self::parse(&text)
    }

    pub fn to_f64(self) -> f64 {
        self.minor as f64 / 10f64.powi(i32::from(self.scale))
    }

    pub fn format(self) -> String {
        if self.scale == 0 {
            return self.minor.to_string();
        }
        let power = 10i64.pow(u32::from(self.scale));
        let integer = self.minor / power;
        let fraction = (self.minor % power).abs();
        let sign = if self.minor < 0 && integer == 0 {
            "-"
        } else {
            ""
        };
        format!(
            "{sign}{integer}.{fraction:0width$}",
            width = usize::from(self.scale)
        )
    }

    fn aligned(self, scale: u8) -> Option<i128> {
        let factor = 10i128.checked_pow(u32::from(scale - self.scale))?;
        Some(i128::from(self.minor) * factor)
    }

    fn from_i128(minor: i128, scale: u8) -> Option<Self> {
        Self::new(i64::try_from(minor).ok()?, scale)
    }

    pub fn checked_add(self, other: Self) -> Option<Self> {
        let scale = self.scale.max(other.scale);
        Self::from_i128(self.aligned(scale)? + other.aligned(scale)?, scale)
    }

    pub fn checked_sub(self, other: Self) -> Option<Self> {
        let scale = self.scale.max(other.scale);
        Self::from_i128(self.aligned(scale)? - other.aligned(scale)?, scale)
    }

    pub fn checked_mul(self, other: Self) -> Option<Self> {
        let scale = self.scale.checked_add(other.scale)?;
        Self::from_i128(i128::from(self.minor) * i128::from(other.minor), scale)
    }

    pub fn checked_div(self, other: Self) -> Option<Self> {
        if other.minor == 0 {
            return None;
        }
        // Look for an exact decimal quotient in 0..=10 fractional digits
        // before falling back to a rounded f64 result.
        for target in 0..=10u8 {
            let exponent = i32::from(other.scale) + i32::from(target) - i32::from(self.scale);
            let (numerator, denominator) = if exponent >= 0 {
                let Some(factor) = 10i128.checked_pow(exponent as u32) else {
                    continue;
                };
                let Some(numerator) = i128::from(self.minor).checked_mul(factor) else {
                    continue;
                };
                (numerator, i128::from(other.minor))
            } else {
                let Some(factor) = 10i128.checked_pow((-exponent) as u32) else {
                    continue;
                };
                let Some(denominator) = i128::from(other.minor).checked_mul(factor) else {
                    continue;
                };
                (i128::from(self.minor), denominator)
            };
            if numerator % denominator == 0
                && let Some(value) = Self::from_i128(numerator / denominator, target)
            {
                return Some(value);
            }
        }
        let value = self.to_f64() / other.to_f64();
        if !value.is_finite() || value.abs() > 9e18 {
            return None;
        }
        let mut text = format!("{value:.10}");
        while text.ends_with('0') {
            text.pop();
        }
        if text.ends_with('.') {
            text.pop();
        }
        Self::parse(&text)
    }

    pub fn checked_rem(self, other: Self) -> Option<Self> {
        if other.minor == 0 {
            return None;
        }
        let scale = self.scale.max(other.scale);
        let left = self.aligned(scale)?;
        let right = other.aligned(scale)?;
        // Match floor division so (a // b) * b + (a % b) == a and the
        // remainder follows the divisor's sign, as integer % does.
        let mut quotient = left / right;
        if left % right != 0 && (left < 0) != (right < 0) {
            quotient -= 1;
        }
        Self::from_i128(left - quotient * right, scale)
    }

    pub fn checked_floor_div(self, other: Self) -> Option<Self> {
        if other.minor == 0 {
            return None;
        }
        let scale = self.scale.max(other.scale);
        let left = self.aligned(scale)?;
        let right = other.aligned(scale)?;
        let mut quotient = left / right;
        if left % right != 0 && (left < 0) != (right < 0) {
            quotient -= 1;
        }
        Self::from_i128(quotient, 0)
    }

    pub fn checked_pow(self, exponent: i64) -> Option<Self> {
        let power = u32::try_from(exponent.unsigned_abs()).ok()?;
        let mut result = Self::new(1, 0)?;
        let mut base = self;
        let mut remaining = power;
        while remaining > 0 {
            if remaining & 1 == 1 {
                result = result.checked_mul(base)?;
            }
            remaining >>= 1;
            if remaining > 0 {
                base = base.checked_mul(base)?;
            }
        }
        if exponent < 0 {
            Self::new(1, 0)?.checked_div(result)
        } else {
            Some(result)
        }
    }

    pub fn cmp_decimal(self, other: Self) -> std::cmp::Ordering {
        let scale = self.scale.max(other.scale);
        match (self.aligned(scale), other.aligned(scale)) {
            (Some(left), Some(right)) => left.cmp(&right),
            _ => self
                .to_f64()
                .partial_cmp(&other.to_f64())
                .unwrap_or(std::cmp::Ordering::Equal),
        }
    }
}

/// Insertion-ordered dictionary with a hash lookup index.
///
/// `entries` is the source of truth for order; `index` maps a key hash to the
/// slots that share it. The index is built on the first hashable lookup after
/// [`INDEX_THRESHOLD`] entries and is kept in sync by [`DictValue::insert`] and
/// [`DictValue::push_with_hash`]. Any other mutation through `DerefMut`
/// invalidates it.
///
/// Keys that are lists or dictionaries are not hashed: their equality is
/// structural and may recurse, so they stay in `entries` and are found by a
/// linear scan. That path is only as expensive as the number of exotic keys.
const INDEX_THRESHOLD: usize = 16;

/// FxHash-style hasher: a multiply-xor step over 64-bit words. It is used for
/// the dictionary's internal hash map, not for untrusted input in a network
/// protocol, so collision resistance is not a goal.
#[derive(Clone, Copy, Default)]
pub struct FxHasher {
    hash: u64,
}

impl FxHasher {
    const SEED: u64 = 0x51_7c_c1_b7_27_22_0a_95;

    fn add(&mut self, word: u64) {
        self.hash = (self.hash.rotate_left(5) ^ word).wrapping_mul(Self::SEED);
    }
}

impl Hasher for FxHasher {
    fn write(&mut self, bytes: &[u8]) {
        let (chunks, remainder) = bytes.as_chunks::<8>();
        for chunk in chunks {
            self.add(u64::from_ne_bytes(*chunk));
        }
        if !remainder.is_empty() {
            let mut tail = 0u64;
            for (shift, byte) in remainder.iter().enumerate() {
                tail |= u64::from(*byte) << (shift * 8);
            }
            self.add(tail);
        }
    }

    fn write_u8(&mut self, value: u8) {
        self.add(u64::from(value));
    }

    fn write_u32(&mut self, value: u32) {
        self.add(u64::from(value));
    }

    fn write_u64(&mut self, value: u64) {
        self.add(value);
    }

    fn write_usize(&mut self, value: usize) {
        self.add(value as u64);
    }

    fn finish(&self) -> u64 {
        self.hash
    }
}

#[derive(Clone, Copy, Default)]
pub struct FxBuildHasher;

impl BuildHasher for FxBuildHasher {
    type Hasher = FxHasher;

    fn build_hasher(&self) -> Self::Hasher {
        FxHasher::default()
    }
}

#[derive(Clone, Default)]
pub struct DictValue {
    entries: Vec<(Value, Value)>,
    index: RefCell<Option<HashMap<u64, Vec<usize>, FxBuildHasher>>>,
}

impl DictValue {
    pub fn new(entries: Vec<(Value, Value)>) -> Self {
        Self {
            entries,
            index: RefCell::new(None),
        }
    }

    pub fn find_index<H, E>(&self, key: Value, hash: H, equal: E) -> Option<usize>
    where
        H: Fn(Value) -> Option<u64>,
        E: Fn(Value, Value) -> bool,
    {
        if self.entries.len() <= INDEX_THRESHOLD {
            return self
                .entries
                .iter()
                .position(|(candidate, _)| equal(*candidate, key));
        }
        let key_hash = hash(key);
        self.find_index_hashed(key, key_hash, &hash, equal)
    }

    fn find_index_hashed<H, E>(
        &self,
        key: Value,
        key_hash: Option<u64>,
        hash: &H,
        equal: E,
    ) -> Option<usize>
    where
        H: Fn(Value) -> Option<u64>,
        E: Fn(Value, Value) -> bool,
    {
        if self.entries.len() <= INDEX_THRESHOLD {
            return self
                .entries
                .iter()
                .position(|(candidate, _)| equal(*candidate, key));
        }
        let Some(key_hash) = key_hash else {
            return self
                .entries
                .iter()
                .position(|(candidate, _)| equal(*candidate, key));
        };
        let mut index = self.index.borrow_mut();
        let map = index.get_or_insert_with(|| {
            let mut map: HashMap<u64, Vec<usize>, FxBuildHasher> =
                HashMap::with_capacity_and_hasher(self.entries.len(), FxBuildHasher);
            for (position, (candidate, _)) in self.entries.iter().enumerate() {
                if let Some(candidate_hash) = hash(*candidate) {
                    map.entry(candidate_hash).or_default().push(position);
                }
            }
            map
        });
        map.get(&key_hash).and_then(|positions| {
            positions
                .iter()
                .copied()
                .find(|position| equal(self.entries[*position].0, key))
        })
    }

    pub fn insert<H, E>(&mut self, key: Value, value: Value, hash: H, equal: E)
    where
        H: Fn(Value) -> Option<u64>,
        E: Fn(Value, Value) -> bool,
    {
        let key_hash = hash(key);
        if let Some(position) = self.find_index_hashed(key, key_hash, &hash, equal) {
            self.set_value(position, value);
        } else {
            self.push_with_hash(key, value, key_hash);
        }
    }

    pub fn set_value(&mut self, position: usize, value: Value) {
        self.entries[position].1 = value;
    }

    pub fn push_with_hash(&mut self, key: Value, value: Value, key_hash: Option<u64>) {
        let position = self.entries.len();
        self.entries.push((key, value));
        if let (Some(hash), Some(map)) = (key_hash, self.index.get_mut().as_mut()) {
            map.entry(hash).or_default().push(position);
        }
    }

    /// Removes the entry at `position`, preserving the order of the rest.
    /// The index is invalidated because every later position shifts down.
    pub fn remove_at(&mut self, position: usize) -> Option<(Value, Value)> {
        if position >= self.entries.len() {
            return None;
        }
        *self.index.get_mut() = None;
        Some(self.entries.remove(position))
    }

    /// Approximate resident size in O(1). Per-bucket `Vec` allocations are
    /// not summed because this runs on every mutation; the table capacity and
    /// entry buffer dominate and keep the memory limit responsive.
    pub fn heap_bytes(&self) -> usize {
        let entries = self.entries.capacity() * std::mem::size_of::<(Value, Value)>();
        let index = self.index.borrow();
        let index_bytes = index.as_ref().map_or(0, |map| {
            map.capacity() * std::mem::size_of::<(u64, Vec<usize>)>()
        });
        entries + index_bytes
    }
}

impl From<Vec<(Value, Value)>> for DictValue {
    fn from(entries: Vec<(Value, Value)>) -> Self {
        Self::new(entries)
    }
}

impl fmt::Debug for DictValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(&self.entries).finish()
    }
}

impl PartialEq for DictValue {
    fn eq(&self, other: &Self) -> bool {
        self.entries == other.entries
    }
}

impl Deref for DictValue {
    type Target = Vec<(Value, Value)>;

    fn deref(&self) -> &Self::Target {
        &self.entries
    }
}

impl DerefMut for DictValue {
    fn deref_mut(&mut self) -> &mut Self::Target {
        *self.index.get_mut() = None;
        &mut self.entries
    }
}

impl<'a> IntoIterator for &'a DictValue {
    type Item = &'a (Value, Value);
    type IntoIter = std::slice::Iter<'a, (Value, Value)>;

    fn into_iter(self) -> Self::IntoIter {
        self.entries.iter()
    }
}

impl IntoIterator for DictValue {
    type Item = (Value, Value);
    type IntoIter = std::vec::IntoIter<(Value, Value)>;

    fn into_iter(self) -> Self::IntoIter {
        self.entries.into_iter()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FunctionValue {
    pub proto: u32,
    pub is_async: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ClosureValue {
    pub proto: u32,
    pub is_async: bool,
    pub captures: Vec<Value>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FutureState {
    Pending,
    Fulfilled(Value),
    Rejected(Value),
    Cancelled,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FutureValue {
    pub state: FutureState,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ClassValue {
    pub name: String,
    pub base: Option<ObjId>,
    pub methods: Vec<(String, Value)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct InstanceValue {
    pub class: ObjId,
    pub fields: Vec<(String, Value)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BoundMethodValue {
    pub receiver: ObjId,
    pub method: Value,
}

/// A class method reached through the class itself (`A.init`), so the caller
/// passes the receiver explicitly: `A.init(me, x)`.
#[derive(Clone, Debug, PartialEq)]
pub struct UnboundMethodValue {
    pub method: Value,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn int_hash(value: Value) -> Option<u64> {
        match value {
            Value::Int(value) => Some(value as u64),
            _ => None,
        }
    }

    fn decimal(text: &str) -> DecimalValue {
        DecimalValue::parse(text).unwrap()
    }

    #[test]
    fn decimal_division_keeps_large_exact_quotients() {
        let quotient = decimal("922337204").checked_div(decimal("1")).unwrap();
        assert_eq!(quotient.format(), "922337204");
        let maximum = decimal("9223372036854775807");
        assert_eq!(
            maximum.checked_div(decimal("1")).unwrap().format(),
            "9223372036854775807"
        );
        assert_eq!(
            decimal("1").checked_div(decimal("8")).unwrap().format(),
            "0.125"
        );
        assert_eq!(
            decimal("0.3").checked_div(decimal("0.1")).unwrap().format(),
            "3"
        );
    }

    #[test]
    fn decimal_division_rounds_repeating_quotients_to_ten_digits() {
        assert_eq!(
            decimal("1").checked_div(decimal("3")).unwrap().format(),
            "0.3333333333"
        );
    }

    #[test]
    fn decimal_remainder_matches_floor_division() {
        let quotient = decimal("-1").checked_floor_div(decimal("3")).unwrap();
        let remainder = decimal("-1").checked_rem(decimal("3")).unwrap();
        assert_eq!(quotient.format(), "-1");
        assert_eq!(remainder.format(), "2");
        let recomposed = quotient
            .checked_mul(decimal("3"))
            .unwrap()
            .checked_add(remainder)
            .unwrap();
        assert_eq!(recomposed.format(), "-1");
    }

    #[test]
    fn dict_index_is_lazy_and_invalidated_by_mutation() {
        let entries = (0..20)
            .map(|value| (Value::Int(value), Value::Int(value * 10)))
            .collect();
        let mut dict = DictValue::new(entries);
        assert!(dict.index.borrow().is_none());
        assert_eq!(
            dict.find_index(Value::Int(2), int_hash, |a, b| a == b),
            Some(2)
        );
        assert!(dict.index.borrow().is_some());
        dict.push((Value::Int(99), Value::Int(990)));
        assert!(dict.index.borrow().is_none());
        assert_eq!(
            dict.find_index(Value::Int(99), int_hash, |a, b| a == b),
            Some(20)
        );
    }
}
