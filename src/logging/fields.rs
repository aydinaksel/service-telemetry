use std::error::Error;
use std::fmt;

use tracing::field::{Field, Visit};

const MESSAGE_FIELD: &str = "message";
const PLACEHOLDER_START: char = '{';
const PLACEHOLDER_END: char = '}';

#[derive(Clone, Debug, PartialEq)]
pub(super) enum FieldValue {
    Text(String),
    Integer(i64),
    Unsigned(u64),
    Float(f64),
    Boolean(bool),
}

impl fmt::Display for FieldValue {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text(text) => formatter.write_str(text),
            Self::Integer(integer) => write!(formatter, "{integer}"),
            Self::Unsigned(unsigned) => write!(formatter, "{unsigned}"),
            Self::Float(float) => write!(formatter, "{float}"),
            Self::Boolean(boolean) => write!(formatter, "{boolean}"),
        }
    }
}

#[derive(Debug, Default)]
pub(super) struct EventFields {
    pub(super) template: Option<String>,
    pub(super) values: Vec<(&'static str, FieldValue)>,
}

impl EventFields {
    pub(super) fn rendered_message(&self) -> String {
        self.template
            .as_deref()
            .map(|template| render(template, &self.values))
            .unwrap_or_default()
    }

    pub(super) fn values_outside_the_template(
        &self,
    ) -> impl Iterator<Item = &(&'static str, FieldValue)> {
        let template = self.template.as_deref().unwrap_or_default();
        self.values
            .iter()
            .filter(move |(name, _)| !template.contains(&placeholder(name)))
    }

    fn record(&mut self, field: &Field, value: FieldValue) {
        if field.name() == MESSAGE_FIELD {
            self.template = Some(value.to_string());
        } else {
            self.values.push((field.name(), value));
        }
    }
}

impl Visit for EventFields {
    fn record_str(&mut self, field: &Field, value: &str) {
        self.record(field, FieldValue::Text(value.to_owned()));
    }

    fn record_i64(&mut self, field: &Field, value: i64) {
        self.record(field, FieldValue::Integer(value));
    }

    fn record_u64(&mut self, field: &Field, value: u64) {
        self.record(field, FieldValue::Unsigned(value));
    }

    fn record_f64(&mut self, field: &Field, value: f64) {
        self.record(field, FieldValue::Float(value));
    }

    fn record_bool(&mut self, field: &Field, value: bool) {
        self.record(field, FieldValue::Boolean(value));
    }

    fn record_error(&mut self, field: &Field, value: &(dyn Error + 'static)) {
        self.record(field, FieldValue::Text(value.to_string()));
    }

    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        self.record(field, FieldValue::Text(format!("{value:?}")));
    }
}

fn placeholder(name: &str) -> String {
    format!("{PLACEHOLDER_START}{name}{PLACEHOLDER_END}")
}

fn render(template: &str, values: &[(&'static str, FieldValue)]) -> String {
    let mut rendered = String::with_capacity(template.len());
    let mut remaining = template;
    while let Some((literal, after_start)) = remaining.split_once(PLACEHOLDER_START) {
        rendered.push_str(literal);
        let Some((name, after_end)) = after_start.split_once(PLACEHOLDER_END) else {
            rendered.push(PLACEHOLDER_START);
            remaining = after_start;
            continue;
        };
        push_placeholder(&mut rendered, name, values);
        remaining = after_end;
    }
    rendered.push_str(remaining);
    rendered
}

fn push_placeholder(rendered: &mut String, name: &str, values: &[(&'static str, FieldValue)]) {
    if let Some((_, value)) = values.iter().find(|(field_name, _)| *field_name == name) {
        rendered.push_str(&value.to_string());
    } else {
        rendered.push(PLACEHOLDER_START);
        rendered.push_str(name);
        rendered.push(PLACEHOLDER_END);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heartbeat_values() -> Vec<(&'static str, FieldValue)> {
        vec![
            ("edi.switch_state", FieldValue::Text("running".to_owned())),
            ("edi.unfinished_count", FieldValue::Unsigned(3)),
        ]
    }

    #[test]
    fn placeholders_take_the_values_of_their_fields() {
        let rendered = render(
            "EDI transfer is {edi.switch_state}, {edi.unfinished_count} in flight",
            &heartbeat_values(),
        );

        assert_eq!(rendered, "EDI transfer is running, 3 in flight");
    }

    #[test]
    fn a_placeholder_without_a_field_stays_as_written() {
        let rendered = render("{edi.switch_state} with {missing}", &heartbeat_values());

        assert_eq!(rendered, "running with {missing}");
    }

    #[test]
    fn an_unclosed_brace_stays_as_written() {
        let rendered = render("set {edi.switch_state} or {unclosed", &heartbeat_values());

        assert_eq!(rendered, "set running or {unclosed");
    }

    proptest::proptest! {
        #[test]
        fn every_named_field_is_filled_in(
            values in proptest::collection::btree_map("[a-z]{1,8}", "[a-zA-Z0-9 ]{0,12}", 0..6),
        ) {
            let fields: Vec<(&'static str, FieldValue)> = values
                .iter()
                .map(|(name, value)| {
                    let name: &'static str = Box::leak(name.clone().into_boxed_str());
                    (name, FieldValue::Text(value.clone()))
                })
                .collect();
            let template = fields
                .iter()
                .map(|(name, _)| format!("<{{{name}}}>"))
                .collect::<Vec<_>>()
                .concat();

            let rendered = render(&template, &fields);

            let expected = values
                .values()
                .map(|value| format!("<{value}>"))
                .collect::<Vec<_>>()
                .concat();
            proptest::prop_assert_eq!(rendered, expected);
        }
    }

    #[test]
    fn a_template_without_placeholders_is_unchanged() {
        assert_eq!(
            render("sync finished", &heartbeat_values()),
            "sync finished"
        );
    }
}
