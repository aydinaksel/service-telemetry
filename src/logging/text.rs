use std::fmt;

use tracing::{Event, Level, Subscriber};
use tracing_subscriber::fmt::format::{FormatEvent, FormatFields, Writer};
use tracing_subscriber::fmt::time::{FormatTime, SystemTime};
use tracing_subscriber::fmt::{FmtContext, FormattedFields};
use tracing_subscriber::registry::LookupSpan;

use super::fields::EventFields;

const DIM: &str = "\u{1b}[2m";
const RESET: &str = "\u{1b}[0m";

pub(super) struct RenderedText;

fn level_color(level: Level) -> &'static str {
    match level {
        Level::ERROR => "\u{1b}[31m",
        Level::WARN => "\u{1b}[33m",
        Level::INFO => "\u{1b}[32m",
        Level::DEBUG => "\u{1b}[34m",
        Level::TRACE => "\u{1b}[35m",
    }
}

fn styled(writer: &mut Writer<'_>, style: &str, text: impl fmt::Display) -> fmt::Result {
    if writer.has_ansi_escapes() {
        write!(writer, "{style}{text}{RESET}")
    } else {
        write!(writer, "{text}")
    }
}

fn write_timestamp(writer: &mut Writer<'_>) -> fmt::Result {
    let mut timestamp = String::new();
    SystemTime.format_time(&mut Writer::new(&mut timestamp))?;
    styled(writer, DIM, timestamp)
}

fn write_spans<S, N>(writer: &mut Writer<'_>, context: &FmtContext<'_, S, N>) -> fmt::Result
where
    S: Subscriber + for<'span> LookupSpan<'span>,
    N: for<'writer> FormatFields<'writer> + 'static,
{
    let Some(scope) = context.event_scope() else {
        return Ok(());
    };
    for span in scope.from_root() {
        write!(writer, "{}", span.name())?;
        let extensions = span.extensions();
        if let Some(fields) = extensions
            .get::<FormattedFields<N>>()
            .filter(|fields| !fields.is_empty())
        {
            write!(writer, "{{{fields}}}")?;
        }
        writer.write_str(": ")?;
    }
    Ok(())
}

impl<S, N> FormatEvent<S, N> for RenderedText
where
    S: Subscriber + for<'span> LookupSpan<'span>,
    N: for<'writer> FormatFields<'writer> + 'static,
{
    fn format_event(
        &self,
        context: &FmtContext<'_, S, N>,
        mut writer: Writer<'_>,
        event: &Event<'_>,
    ) -> fmt::Result {
        let metadata = event.metadata();
        let mut fields = EventFields::default();
        event.record(&mut fields);

        write_timestamp(&mut writer)?;
        writer.write_char(' ')?;
        styled(
            &mut writer,
            level_color(*metadata.level()),
            format_args!("{:>5}", metadata.level()),
        )?;
        writer.write_char(' ')?;
        write_spans(&mut writer, context)?;
        styled(&mut writer, DIM, format_args!("{}:", metadata.target()))?;
        write!(writer, " {}", fields.rendered_message())?;
        for (name, value) in fields.values_outside_the_template() {
            writer.write_char(' ')?;
            styled(&mut writer, DIM, format_args!("{name}={value}"))?;
        }
        writeln!(writer)
    }
}
