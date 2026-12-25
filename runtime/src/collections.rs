/// Return an array's length as a RustScript `int`.
pub fn array_length<T>(values: &[T]) -> i64 {
    i64::try_from(values.len()).expect("RustScript array length exceeds int range")
}

/// Append one value to an array and return its new length.
pub fn array_push<T>(values: &mut Vec<T>, value: T) -> i64 {
    values.push(value);
    array_length(values)
}

/// Check whether an array contains a value using its element equality.
pub fn array_includes<T: PartialEq>(values: &[T], value: &T) -> bool {
    values.contains(value)
}
