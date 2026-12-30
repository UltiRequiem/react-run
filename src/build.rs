use minreq::get;
use std::{fs, sync};
use swc::config::{JscConfig, Options, TransformConfig};
use swc_common::{
    errors::{ColorConfig, Handler},
    FileName, SourceMap,
};
use swc_ecma_transforms_react as react;
use url::Url;

static TEMPLATE: &str = include_str!("template.html");

fn compile_jsx(app: &str) -> String {
    let cm = sync::Arc::<SourceMap>::default();

    let fm = cm.new_source_file(
        FileName::Custom("temp_file_name".into()).into(),
        app.to_owned(),
    );

    let handler = sync::Arc::new(Handler::with_tty_emitter(
        ColorConfig::Auto,
        true,
        false,
        Some(cm.clone()),
    ));

    let c = swc::Compiler::new(cm.clone());

    // swc panics without its thread local globals.
    let output = swc_common::GLOBALS
        .set(&Default::default(), || {
            c.process_js_file(
                fm,
                &handler,
                &Options {
                    config: swc::config::Config {
                        jsc: JscConfig {
                            syntax: Some(swc_ecma_parser::Syntax::Typescript(
                                swc_ecma_parser::TsSyntax {
                                    tsx: true,
                                    ..Default::default()
                                },
                            )),
                            // Modern browsers run this. Lowering classes would import
                            // @swc/helpers, which they cannot resolve.
                            target: Some(swc_ecma_ast::EsVersion::Es2022),
                            // The template imports React itself, so keep
                            // React.createElement output.
                            transform: Some(TransformConfig {
                                react: react::Options {
                                    runtime: Some(react::Runtime::Classic),
                                    ..Default::default()
                                },
                                ..Default::default()
                            })
                            .into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    },
                    ..Default::default()
                },
            )
        })
        .expect("failed to process file");

    output.code
}

fn is_valid_url(url: &str) -> bool {
    Url::parse(url).is_ok()
}

pub fn react_app(file: &str) -> String {
    let app = if is_valid_url(file) {
        get(file)
            .send()
            .unwrap_or_else(|e| panic!("Error fetching \"{}\": {:?}", file, e))
            .as_str()
            .unwrap_or_else(|e| panic!("Error parsing response as string: {:?}", e))
            .to_owned()
    } else {
        fs::read_to_string(file)
            .unwrap_or_else(|e| panic!("Could not read file \"{}\": {:?}.", file, e))
    };

    let compiled_app = compile_jsx(&app);

    TEMPLATE.replace("// APP", &compiled_app)
}

#[cfg(test)]
mod tests {
    use super::compile_jsx;

    #[test]
    fn compiles_tsx_to_create_element() {
        let output = compile_jsx("const App = (p: { n: string }) => <h1>{p.n}</h1>;");

        assert!(output.contains("React.createElement(\"h1\""), "{output}");
        assert!(!output.contains("jsx-runtime"), "{output}");
    }

    #[test]
    fn keeps_classes_and_needs_no_helpers() {
        let output = compile_jsx("class App { state = { n: 1 }; render() { return <p />; } }");

        assert!(output.contains("class App"), "{output}");
        assert!(!output.contains("@swc/helpers"), "{output}");
    }
}
