use proc_macro::TokenStream;
use quote::quote;
use syn::parse_macro_input;
use syn::spanned::Spanned;
use syn::{parse_quote, Error, Expr, Ident, ItemFn, LitStr, ReturnType, Token};

#[proc_macro_attribute]
pub fn main(args: TokenStream, input: TokenStream) -> TokenStream {
    expand_runtime_entry(args, input, EntryKind::Main)
}

#[proc_macro_attribute]
pub fn test(args: TokenStream, input: TokenStream) -> TokenStream {
    expand_runtime_entry(args, input, EntryKind::Test)
}

#[derive(Clone, Copy)]
enum EntryKind {
    Main,
    Test,
}

#[derive(Default)]
struct MacroArgs {
    profile: Option<Expr>,
}

fn expand_runtime_entry(args: TokenStream, input: TokenStream, kind: EntryKind) -> TokenStream {
    let args = parse_macro_input!(args with parse_args);
    let function = parse_macro_input!(input as ItemFn);

    if let Err(error) = validate_function(&function, kind) {
        return error.to_compile_error().into();
    }

    let profile = args
        .profile
        .unwrap_or_else(|| parse_quote!(::llam::Profile::Balanced));

    let attrs = function.attrs;
    let vis = function.vis;
    let sig = function.sig;
    let name = sig.ident;
    let ret = sig.output;
    let block = function.block;

    match kind {
        EntryKind::Main => {
            let expanded = quote! {
                #(#attrs)*
                #vis fn #name() -> ::llam::Result<()> {
                    ::llam::run_with_profile(#profile, move || {
                        let __llam_result = (|| #ret #block)();
                        ::llam::__private::IntoMainResult::into_main_result(__llam_result)
                    })
                }
            };
            expanded.into()
        }
        EntryKind::Test => {
            let mut attrs = attrs;
            attrs.push(parse_quote!(#[test]));
            let expanded = quote! {
                #(#attrs)*
                #vis fn #name() -> ::llam::Result<()> {
                    ::llam::__private::run_test(#profile, move || {
                        let __llam_result = (|| #ret #block)();
                        ::llam::__private::IntoMainResult::into_main_result(__llam_result)
                    })
                }
            };
            expanded.into()
        }
    }
}

fn parse_args(input: syn::parse::ParseStream<'_>) -> syn::Result<MacroArgs> {
    let mut args = MacroArgs::default();

    while !input.is_empty() {
        let key = input.parse::<Ident>()?;
        if key != "profile" {
            return Err(Error::new(key.span(), "unsupported LLAM macro argument"));
        }
        if args.profile.is_some() {
            return Err(Error::new(key.span(), "duplicate profile argument"));
        }

        input.parse::<Token![=]>()?;
        if input.peek(LitStr) {
            let raw = input.parse::<LitStr>()?;
            args.profile = Some(profile_from_string(&raw)?);
        } else {
            args.profile = Some(input.parse::<Expr>()?);
        }

        if input.peek(Token![,]) {
            input.parse::<Token![,]>()?;
        }
    }

    Ok(args)
}

fn profile_from_string(value: &LitStr) -> syn::Result<Expr> {
    let profile = match value.value().as_str() {
        "balanced" | "Balanced" => quote!(::llam::Profile::Balanced),
        "release_fast" | "release-fast" | "ReleaseFast" => quote!(::llam::Profile::ReleaseFast),
        "debug_safe" | "debug-safe" | "DebugSafe" => quote!(::llam::Profile::DebugSafe),
        "io_latency" | "io-latency" | "IoLatency" => quote!(::llam::Profile::IoLatency),
        _ => {
            return Err(Error::new(
                value.span(),
                "unknown LLAM profile; expected balanced, release_fast, debug_safe, or io_latency",
            ));
        }
    };
    syn::parse2(profile)
}

fn validate_function(function: &ItemFn, kind: EntryKind) -> syn::Result<()> {
    if !function.sig.inputs.is_empty() {
        return Err(Error::new(
            function.sig.inputs.span(),
            "LLAM runtime entry functions cannot take arguments",
        ));
    }
    if function.sig.asyncness.is_some() {
        return Err(Error::new(
            function.sig.asyncness.span(),
            "LLAM runtime entry functions are synchronous; remove async",
        ));
    }
    if function.sig.constness.is_some() {
        return Err(Error::new(
            function.sig.constness.span(),
            "LLAM runtime entry functions cannot be const",
        ));
    }
    if function.sig.unsafety.is_some() {
        return Err(Error::new(
            function.sig.unsafety.span(),
            "LLAM runtime entry functions cannot be unsafe",
        ));
    }
    if !function.sig.generics.params.is_empty() {
        return Err(Error::new(
            function.sig.generics.span(),
            "LLAM runtime entry functions cannot be generic",
        ));
    }
    if function.sig.generics.where_clause.is_some() {
        return Err(Error::new(
            function.sig.generics.where_clause.span(),
            "LLAM runtime entry functions cannot have a where clause",
        ));
    }
    if matches!(kind, EntryKind::Main) && function.sig.ident != "main" {
        return Err(Error::new(
            function.sig.ident.span(),
            "the #[llam::main] attribute must be used on fn main",
        ));
    }
    match &function.sig.output {
        ReturnType::Default => Ok(()),
        ReturnType::Type(_, _) => Ok(()),
    }
}
