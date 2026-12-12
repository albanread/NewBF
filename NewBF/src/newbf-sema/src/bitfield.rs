//! N19: `[Bitfield]` fields.
//!
//! Upstream's `BitfieldAttribute` (corlib `Bitfield.bf`) is a `[Comptime]`
//! `OnFieldInit` that emits one property per attribute into the declaring
//! type. NewBF does the same at the source level, before lowering: for each
//! `[Bitfield<T>(prot, spec, "Name")]` on a field it writes a property
//! `prot [static] T Name { get => …; set [mut] { … } }` that reads and
//! writes those bits of the field, and splices it into the type body (the
//! file is re-parsed, as the generator rewrite does).
//!
//! The bit positions follow upstream's rules: a spec without a position
//! continues where the previous bitfield on the same field ended (`Bits`,
//! `ValueRange`, `Auto`), or, reversed (`…Rev`), below the previous one
//! starting from the top bit. A signed type reads back sign-extended; a
//! `ValueRange` is stored as the value itself (as upstream), in just enough
//! bits for its bounds.
//!
//! Not done: upstream's `Runtime.Assert` range checks in the setter (a
//! `[Checked]` debug check), `BitRange` and `ValueRangeAt`. A bitfield NewBF
//! cannot lay out is left out, so a use of it is an ordinary "no member"
//! diagnostic, never wrong bits.

use crate::fxmap::HashMap;

use newbf_parser::{Attribute, Expr, Item, Member, Modifier, TypeDecl, TypeKind};

/// An enum's value range, for `Bitfield<SomeEnum>`.
#[derive(Clone, Copy)]
pub(crate) struct EnumRange {
    min: i128,
    max: i128,
}

fn text<'a>(src: &'a str, lo: u32, hi: u32) -> &'a str {
    src.get(lo as usize..hi as usize).unwrap_or("")
}

fn parse_int(s: &str) -> Option<i128> {
    let s = s.trim();
    let (neg, s) = match s.strip_prefix('-') {
        Some(r) => (true, r.trim()),
        None => (false, s),
    };
    let s = s.trim_end_matches(|c: char| c == 'u' || c == 'U' || c == 'l' || c == 'L');
    let v = if let Some(h) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        i128::from_str_radix(&h.replace('\'', ""), 16).ok()?
    } else {
        s.replace('\'', "").parse::<i128>().ok()?
    };
    Some(if neg { -v } else { v })
}

/// Every enum's value range, by simple name.
pub(crate) fn collect_enum_ranges(items: &[Item], src: &str, out: &mut HashMap<String, EnumRange>) {
    for item in items {
        match item {
            Item::Namespace { body: Some(body), .. } => collect_enum_ranges(body, src, out),
            Item::Type(td) => enum_ranges_in(td, src, out),
            _ => {}
        }
    }
}

fn enum_ranges_in(td: &TypeDecl, src: &str, out: &mut HashMap<String, EnumRange>) {
    if td.kind == TypeKind::Enum {
        let mut next: i128 = 0;
        let mut r: Option<EnumRange> = None;
        let mut ok = true;
        for m in &td.members {
            if let Member::EnumCase { value, payload, .. } = m {
                if !payload.is_empty() {
                    ok = false;
                    break;
                }
                let v = match value {
                    Some(e) => match parse_int(text(src, e.span().lo, e.span().hi)) {
                        Some(v) => v,
                        None => {
                            ok = false;
                            break;
                        }
                    },
                    None => next,
                };
                next = v + 1;
                r = Some(match r {
                    Some(r) => EnumRange { min: r.min.min(v), max: r.max.max(v) },
                    None => EnumRange { min: v, max: v },
                });
            }
        }
        if ok && let Some(r) = r {
            out.insert(text(src, td.name.lo, td.name.hi).to_string(), r);
        }
    }
    for m in &td.members {
        if let Member::Nested(n) = m {
            enum_ranges_in(n, src, out);
        }
    }
}

/// `(bits, signed)` of a primitive type name.
fn prim_bits(name: &str) -> Option<(u32, bool)> {
    Some(match name {
        "bool" => (1, false),
        "int8" => (8, true),
        "uint8" | "char8" => (8, false),
        "int16" => (16, true),
        "uint16" | "char16" => (16, false),
        "int32" => (32, true),
        "uint32" | "char32" => (32, false),
        "int64" | "int" | "intptr" => (64, true),
        "uint64" | "uint" | "uintptr" => (64, false),
        _ => return None,
    })
}

/// Upstream's `GetBitSize`: bits for values in `min..=max`.
fn bit_size(min: i128, max: i128, signed: bool) -> u32 {
    let a = if min < 0 { !min } else { min };
    let b = if max < 0 { !max } else { max };
    let mut value = (a | b) as u128;
    let mut n = 1 + u32::from(signed);
    loop {
        value >>= 1;
        if value == 0 {
            break;
        }
        n += 1;
    }
    n
}

/// `(bit size, signed)` of a bitfield's value type: a primitive or an enum.
fn value_type_bits(name: &str, enums: &HashMap<String, EnumRange>) -> Option<(u32, bool)> {
    if let Some(p) = prim_bits(name) {
        return Some(p);
    }
    let r = enums.get(name.rsplit('.').next().unwrap_or(name))?;
    let signed = r.min < 0;
    Some((bit_size(r.min, r.max, signed), signed))
}

enum Spec {
    Auto,
    AutoRev,
    AutoAt(i128),
    Bits(i128),
    BitsRev(i128),
    BitsAt(i128, i128),
    ValueRange(i128, i128),
    ValueRangeRev(i128, i128),
}

/// `a..<b` → `(a, b - 1)`; `a...b` → `(a, b)`.
fn parse_range(s: &str) -> Option<(i128, i128)> {
    if let Some((a, b)) = s.split_once("..<") {
        return Some((parse_int(a)?, parse_int(b)? - 1));
    }
    if let Some((a, b)) = s.split_once("...") {
        return Some((parse_int(a)?, parse_int(b)?));
    }
    None
}

fn parse_spec(s: &str) -> Option<Spec> {
    let s = s.trim();
    let s = s.strip_prefix('.').unwrap_or(s);
    let s = s.rsplit_once("BitSpec.").map_or(s, |(_, r)| r);
    let (head, args) = match s.split_once('(') {
        Some((h, a)) => (h.trim(), a.trim_end().strip_suffix(')')?.trim()),
        None => (s, ""),
    };
    let ints = || -> Option<Vec<i128>> { args.split(',').map(parse_int).collect() };
    Some(match head {
        "Auto" => Spec::Auto,
        "AutoRev" => Spec::AutoRev,
        "AutoAt" => Spec::AutoAt(parse_int(args)?),
        "Bits" => Spec::Bits(parse_int(args)?),
        "BitsRev" => Spec::BitsRev(parse_int(args)?),
        "BitsAt" => match ints()?.as_slice() {
            [b, p] => Spec::BitsAt(*b, *p),
            _ => return None,
        },
        "ValueRange" => {
            let (a, b) = parse_range(args)?;
            Spec::ValueRange(a, b)
        }
        "ValueRangeRev" => {
            let (a, b) = parse_range(args)?;
            Spec::ValueRangeRev(a, b)
        }
        _ => return None,
    })
}

/// `Bitfield` / `Bitfield<T>` (optionally qualified): the generic argument.
fn bitfield_attr(a: &Attribute, src: &str) -> Option<Option<String>> {
    let t = text(src, a.span.lo, a.span.hi);
    let head = t.split('(').next().unwrap_or("").trim();
    let (name, garg) = match head.split_once('<') {
        Some((n, g)) => (n.trim(), Some(g.trim_end_matches('>').trim().to_string())),
        None => (head, None),
    };
    let simple = name.rsplit('.').next().unwrap_or(name);
    matches!(simple, "Bitfield" | "BitfieldAttribute").then_some(garg)
}

/// One generated property, or `None` when NewBF cannot lay it out.
struct Gen {
    text: String,
    /// The position after this bitfield, for the next on the same field.
    next_pos: i128,
}

#[allow(clippy::too_many_arguments)]
fn gen_one(
    a: &Attribute,
    garg: Option<String>,
    field: &str,
    field_ty: &str,
    is_static: bool,
    in_struct: bool,
    prev_pos: Option<i128>,
    src: &str,
    enums: &HashMap<String, EnumRange>,
) -> Option<Gen> {
    let (ubits, _) = prim_bits(field_ty)?;
    let ubits = ubits as i128;
    let args: Vec<&str> = a
        .args
        .iter()
        .map(|e: &Expr| text(src, e.span().lo, e.span().hi).trim())
        .collect();
    // (protection, [spec,] "name" [, access])
    let prot = args.first()?.rsplit('.').next()?.trim();
    let (spec_text, name_text, access) = match args.as_slice() {
        [_, n] if n.starts_with('"') => ("Auto", *n, None),
        [_, n, acc] if n.starts_with('"') => ("Auto", *n, Some(*acc)),
        [_, s, n] => (*s, *n, None),
        [_, s, n, acc] => (*s, *n, Some(*acc)),
        _ => return None,
    };
    let name = name_text.strip_prefix('"')?.strip_suffix('"')?;
    let read = access.is_none_or(|a| a.contains("Read"));
    let write = access.is_none_or(|a| a.contains("Write"));
    let vty = garg.unwrap_or_else(|| field_ty.to_string());
    let (vbits, vsigned) = value_type_bits(&vty, enums)?;
    let vbits = vbits as i128;
    let spec = parse_spec(spec_text)?;
    let mut pos: Option<i128> = None;
    let (bits, rev) = match spec {
        Spec::Auto => (vbits, false),
        Spec::AutoRev => (vbits, true),
        Spec::AutoAt(p) => {
            pos = Some(p);
            (vbits, false)
        }
        Spec::Bits(b) => (b, false),
        Spec::BitsRev(b) => (b, true),
        Spec::BitsAt(b, p) => {
            pos = Some(p);
            (b, false)
        }
        Spec::ValueRange(lo, hi) => (bit_size(lo, hi, vsigned) as i128, false),
        Spec::ValueRangeRev(lo, hi) => (bit_size(lo, hi, vsigned) as i128, true),
    };
    let pos = match (pos, prev_pos) {
        (Some(p), _) => p,
        (None, Some(p)) if rev => p - bits,
        (None, Some(p)) => p,
        (None, None) if rev => ubits - bits,
        (None, None) => 0,
    };
    if bits <= 0 || pos < 0 || pos + bits > ubits {
        return None;
    }
    let low: i128 = (1i128 << bits) - 1;
    let mask = (low << pos) as i64 as i128;
    let not_mask = (!(low << pos)) as i64 as i128;
    let sign = 1i128 << (bits - 1);
    let prot = match prot {
        "Public" => "public ",
        "Protected" => "protected ",
        _ => "",
    };
    let stat = if is_static { "static " } else { "" };
    let mut s = format!("\n\t{prot}{stat}{vty} {name}\n\t{{\n");
    if read {
        let get = if vty == "bool" {
            format!("(((int64){field} >> {pos}) & {low}) != 0")
        } else if vsigned {
            format!("(.)(((((int64){field} >> {pos}) & {low}) ^ {sign}) - {sign})")
        } else {
            format!("(.)(((int64){field} >> {pos}) & {low})")
        };
        s.push_str(&format!("\t\tget => {get};\n"));
    }
    if write {
        let m = if in_struct && !is_static { " mut" } else { "" };
        let val = if vty == "bool" {
            format!("(value ? {mask} : 0)")
        } else {
            format!("(((int64)value << {pos}) & {mask})")
        };
        s.push_str(&format!(
            "\t\tset{m} {{ {field} = (.)(((int64){field} & {not_mask}) | {val}); }}\n"
        ));
    }
    s.push_str("\t}\n");
    let next_pos = if rev { pos } else { pos + bits };
    Some(Gen { text: s, next_pos })
}

/// Insertions `(offset, text)`: the properties of every `[Bitfield]` field,
/// placed before the closing brace of its type.
pub(crate) fn bitfield_edits(
    items: &[Item],
    src: &str,
    enums: &HashMap<String, EnumRange>,
    out: &mut Vec<(usize, String)>,
) {
    for item in items {
        match item {
            Item::Namespace { body: Some(body), .. } => bitfield_edits(body, src, enums, out),
            Item::Type(td) => type_edits(td, src, enums, out),
            _ => {}
        }
    }
}

fn type_edits(td: &TypeDecl, src: &str, enums: &HashMap<String, EnumRange>, out: &mut Vec<(usize, String)>) {
    let mut props = String::new();
    for m in &td.members {
        match m {
            Member::Field { attributes, modifiers, ty, name, .. } => {
                let mut prev: Option<i128> = None;
                let field = text(src, name.lo, name.hi);
                let fty = text(src, ty.span().lo, ty.span().hi).trim();
                let is_static = modifiers.iter().any(|(mo, _)| matches!(mo, Modifier::Static));
                for a in attributes {
                    let Some(garg) = bitfield_attr(a, src) else { continue };
                    if let Some(g) = gen_one(
                        a,
                        garg,
                        field,
                        fty,
                        is_static,
                        td.kind == TypeKind::Struct,
                        prev,
                        src,
                        enums,
                    ) {
                        prev = Some(g.next_pos);
                        props.push_str(&g.text);
                    }
                }
            }
            Member::Nested(n) => type_edits(n, src, enums, out),
            _ => {}
        }
    }
    if !props.is_empty() {
        let body = text(src, td.span.lo, td.span.hi);
        if let Some(close) = body.rfind('}') {
            out.push((td.span.lo as usize + close, props));
        }
    }
}

/// N19: a static auto-property (`static int sProp { get; set; }`, no
/// accessor bodies) behaves as a static field of that name, so it becomes
/// one: `(lo, hi)` of the accessor block, to be replaced with `;`.
pub(crate) fn static_auto_prop_edits(items: &[Item], src: &str, out: &mut Vec<(usize, usize, &'static str)>) {
    for item in items {
        match item {
            Item::Namespace { body: Some(body), .. } => static_auto_prop_edits(body, src, out),
            Item::Type(td) => auto_props_in(td, src, out),
            _ => {}
        }
    }
}

fn auto_props_in(td: &TypeDecl, src: &str, out: &mut Vec<(usize, usize, &'static str)>) {
    for m in &td.members {
        match m {
            Member::Property { span, modifiers, name, accessors, index_params, explicit_iface, .. }
                if index_params.is_empty()
                    && explicit_iface.is_none()
                    && !accessors.is_empty()
                    && modifiers.iter().any(|(mo, _)| matches!(mo, Modifier::Static))
                    && !modifiers.iter().any(|(mo, _)| matches!(mo, Modifier::Abstract | Modifier::Virtual | Modifier::Override | Modifier::Extern))
                    && accessors.iter().all(|a| matches!(a.body, newbf_parser::MethodBody::None)) =>
            {
                let body = text(src, name.hi, span.hi);
                if body.trim_end().ends_with('}') && body.trim_start().starts_with('{') {
                    // N39: `{ get; } = 8;` leaves the field its value.
                    let value = src[span.hi as usize..].trim_start().starts_with(['=', '~']);
                    out.push((name.hi as usize, span.hi as usize, if value { "" } else { ";" }));
                }
            }
            Member::Nested(n) => auto_props_in(n, src, out),
            _ => {}
        }
    }
}
