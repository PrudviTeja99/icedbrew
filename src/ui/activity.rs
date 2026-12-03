use iced::widget::{
    button, column, container, horizontal_space, row, scrollable, text, Column,
};
use iced::{Alignment, Color, Element, Font, Length};

use crate::types::JobOutput;

use super::{theme, BrewLinuxApp, Message};

impl BrewLinuxApp {
    pub(super) fn job_status_badge(&self, job: &JobOutput) -> (String, Color, Color) {
        let c = theme::colors(self.dark_mode);
        if job.running {
            ("Running...".to_string(), c.accent, c.accent_soft)
        } else if job.exit_code == Some(0) {
            ("Success".to_string(), c.success, c.success_soft)
        } else {
            (
                format!("Exit {}", job.exit_code.unwrap_or(-1)),
                c.danger,
                c.danger_soft,
            )
        }
    }

    pub(super) fn view_activity(&self) -> Element<'_, Message> {
        let dark = self.dark_mode;
        let c = theme::colors(dark);

        let header = row![
            column![
                text("Activity Console").size(26).color(c.text_primary),
                text("Live streaming output from Homebrew commands")
                    .size(12)
                    .color(c.text_muted),
            ]
            .spacing(3),
            horizontal_space(),
            button(text("Clear Completed").size(12))
                .style(theme::secondary_button_style(dark))
                .padding([7, 12])
                .on_press(Message::ClearCompletedJobs),
        ]
        .align_y(Alignment::Center);

        let mut col = Column::new().spacing(12);

        if self.jobs.is_empty() {
            col = col.push(
                container(
                    text("No brew jobs run yet in this session.")
                        .size(14)
                        .color(c.text_muted),
                )
                .padding(20)
                .width(Length::Fill)
                .style(theme::card_style(dark)),
            );
        } else {
            for job in &self.jobs {
                let (status_str, s_fg, s_bg) = self.job_status_badge(job);
                let log_text = job.lines.join("\n");
                col = col.push(
                    container(
                        column![
                            row![
                                text(format!("#{}  {}", job.id, job.command))
                                    .size(14)
                                    .font(Font::MONOSPACE)
                                    .color(c.text_primary),
                                horizontal_space(),
                                text(&job.started_at).size(12).color(c.text_muted),
                                container(text(status_str).size(11).color(s_fg))
                                    .padding([2, 8])
                                    .style(theme::badge_style(s_bg)),
                            ]
                            .spacing(8)
                            .align_y(Alignment::Center),
                            row![
                                container(self.view_progress_bar(job.progress, 8.0))
                                    .width(Length::Fill),
                                text(&job.stage).size(11).color(c.text_muted),
                            ]
                            .spacing(10)
                            .align_y(Alignment::Center),
                            container(
                                text(log_text)
                                    .size(12)
                                    .font(Font::MONOSPACE)
                                    .color(theme::rgb8(226, 232, 240))
                            )
                            .padding(12)
                            .width(Length::Fill)
                            .style(theme::terminal_style(dark)),
                        ]
                        .spacing(10),
                    )
                    .padding(14)
                    .width(Length::Fill)
                    .style(theme::card_style(dark)),
                );
            }
        }

        column![
            header,
            scrollable(col)
                .direction(theme::thin_scrollbar())
                .style(theme::scrollbar_style(dark))
                .height(Length::Fill)
        ]
        .spacing(14)
        .into()
    }
}
