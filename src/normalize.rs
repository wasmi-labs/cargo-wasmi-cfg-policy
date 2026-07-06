//! Normalizes an expanded `syn::File` by removing the permitted hint attributes.
//!
//! The only effect a policy cfg is allowed to have is to add or remove an
//! optimizer-hint attribute (`#[inline*]`, `#[cold]`). By stripping every such
//! attribute from *all* regimes, a compliant crate collapses to identical
//! normalized files; any residual difference is a forbidden effect.

use crate::cli::Policy;
use syn::visit_mut::VisitMut;

/// Removes every permitted hint attribute from `file`, in place.
pub fn normalize(file: &mut syn::File, policy: &Policy) {
    let mut stripper = HintStripper {
        hint_attrs: policy.hint_attrs.clone(),
    };
    // File-level inner attributes (`#![..]`) cannot carry hint attributes, but
    // stripping them too keeps normalization total and cheap.
    retain_non_hint(&mut file.attrs, &stripper.hint_attrs);
    stripper.visit_file_mut(file);
}

/// Returns `true` if `attr`'s path matches one of the permitted hint attributes.
///
/// Matching is by the path's last segment ident, so `inline` covers `inline`,
/// `inline(always)`, and `inline(never)` regardless of the nested tokens.
fn is_hint(attr: &syn::Attribute, hint_attrs: &[String]) -> bool {
    match attr.path().segments.last() {
        Some(segment) => {
            let ident = segment.ident.to_string();
            hint_attrs.contains(&ident)
        }
        None => false,
    }
}

/// Retains only the attributes in `attrs` that are **not** permitted hints.
fn retain_non_hint(attrs: &mut Vec<syn::Attribute>, hint_attrs: &[String]) {
    attrs.retain(|attr| !is_hint(attr, hint_attrs));
}

/// A [`VisitMut`] that strips permitted hint attributes from every
/// attribute-bearing node it visits.
struct HintStripper {
    hint_attrs: Vec<String>,
}

/// Generates a `VisitMut` override for each attribute-bearing node: strip its
/// hint attributes, then delegate to the default visitor so recursion into
/// children still happens.
macro_rules! strip_hint_visitors {
    ($($method:ident => $ty:ty),* $(,)?) => {
        impl VisitMut for HintStripper {
            $(
                fn $method(&mut self, node: &mut $ty) {
                    retain_non_hint(&mut node.attrs, &self.hint_attrs);
                    syn::visit_mut::$method(self, node);
                }
            )*
        }
    };
}

strip_hint_visitors! {
    // Items.
    visit_item_const_mut => syn::ItemConst,
    visit_item_enum_mut => syn::ItemEnum,
    visit_item_extern_crate_mut => syn::ItemExternCrate,
    visit_item_fn_mut => syn::ItemFn,
    visit_item_foreign_mod_mut => syn::ItemForeignMod,
    visit_item_impl_mut => syn::ItemImpl,
    visit_item_macro_mut => syn::ItemMacro,
    visit_item_mod_mut => syn::ItemMod,
    visit_item_static_mut => syn::ItemStatic,
    visit_item_struct_mut => syn::ItemStruct,
    visit_item_trait_mut => syn::ItemTrait,
    visit_item_trait_alias_mut => syn::ItemTraitAlias,
    visit_item_type_mut => syn::ItemType,
    visit_item_union_mut => syn::ItemUnion,
    visit_item_use_mut => syn::ItemUse,
    // Inherent/trait-impl items.
    visit_impl_item_const_mut => syn::ImplItemConst,
    visit_impl_item_fn_mut => syn::ImplItemFn,
    visit_impl_item_macro_mut => syn::ImplItemMacro,
    visit_impl_item_type_mut => syn::ImplItemType,
    // Trait items.
    visit_trait_item_const_mut => syn::TraitItemConst,
    visit_trait_item_fn_mut => syn::TraitItemFn,
    visit_trait_item_macro_mut => syn::TraitItemMacro,
    visit_trait_item_type_mut => syn::TraitItemType,
    // Foreign (`extern` block) items.
    visit_foreign_item_fn_mut => syn::ForeignItemFn,
    visit_foreign_item_static_mut => syn::ForeignItemStatic,
    visit_foreign_item_type_mut => syn::ForeignItemType,
    visit_foreign_item_macro_mut => syn::ForeignItemMacro,
    // Struct/enum shapes.
    visit_field_mut => syn::Field,
    visit_variant_mut => syn::Variant,
    // Statements, arms, and expressions that carry attributes.
    visit_local_mut => syn::Local,
    visit_arm_mut => syn::Arm,
    visit_expr_closure_mut => syn::ExprClosure,
    // Function arguments and struct-literal fields.
    visit_receiver_mut => syn::Receiver,
    visit_pat_type_mut => syn::PatType,
    visit_field_value_mut => syn::FieldValue,
    visit_bare_fn_arg_mut => syn::BareFnArg,
    visit_variadic_mut => syn::Variadic,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn default_policy() -> Policy {
        Policy {
            cfg_names: vec!["wasmi_opt_size".into(), "wasmi_opt_speed".into()],
            hint_attrs: vec!["inline".into(), "cold".into()],
        }
    }

    fn normalized_string(src: &str) -> String {
        let mut file = syn::parse_file(src).expect("test source must parse");
        normalize(&mut file, &default_policy());
        prettyplease::unparse(&file)
    }

    #[test]
    fn strips_all_inline_and_cold_forms() {
        let with_hints = r#"
            #[inline]
            fn a() {}
            #[inline(always)]
            fn b() {}
            #[inline(never)]
            fn c() {}
            #[cold]
            fn d() {}
        "#;
        let without = r#"
            fn a() {}
            fn b() {}
            fn c() {}
            fn d() {}
        "#;
        assert_eq!(normalized_string(with_hints), normalized_string(without));
    }

    #[test]
    fn strips_hints_on_impl_methods() {
        let with_hints = r#"
            struct S;
            impl S {
                #[inline(always)]
                fn m(&self) {}
            }
        "#;
        let without = r#"
            struct S;
            impl S {
                fn m(&self) {}
            }
        "#;
        assert_eq!(normalized_string(with_hints), normalized_string(without));
    }

    #[test]
    fn keeps_non_hint_attributes() {
        // A `track_caller` difference must survive normalization so it is caught.
        let with_track_caller = r#"
            #[inline]
            #[track_caller]
            fn a() {}
        "#;
        let without = r#"
            fn a() {}
        "#;
        assert_ne!(
            normalized_string(with_track_caller),
            normalized_string(without)
        );
    }

    #[test]
    fn extra_item_is_not_erased() {
        let with_extra = r#"
            fn a() {}
            fn extra() {}
        "#;
        let without = r#"
            fn a() {}
        "#;
        assert_ne!(normalized_string(with_extra), normalized_string(without));
    }
}
