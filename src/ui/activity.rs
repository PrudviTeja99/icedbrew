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

        let has_completed = self.jobs.iter().any(|j| !j.running);
        let running_count = self.jobs.iter().filter(|j| j.running).count();
        let subtitle = if self.jobs.is_empty() {
            "Live streaming output from Homebrew commands".to_string()
        } else {
            format!(
                "{} job(s) in session • {} running",
                self.jobs.len(),
                running_count
            )
        };

        let mut clear_btn = button(text("Clear Completed").size(12))
            .style(theme::secondary_button_style(dark))
            .padding([7, 12]);
        if has_completed {
            clear_btn = clear_btn.on_press(Message::ClearCompletedJobs);
        }

        let header = row![
            column![
                text("Activity Console").size(26).color(c.text_primary),
                text(subtitle).size(12).color(c.text_muted),
            ]
            .spacing(3),
            horizontal_space(),
            clear_btn,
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
            for (idx, job) in self.jobs.iter().enumerate() {
                let (status_str, s_fg, s_bg) = self.job_status_badge(job);
                let expanded = self.is_job_expanded(idx, job);
                let is_copied = self.copied_job_id == Some(job.id);
                let line_count = job.lines.len();

                let copy_btn = button(
                    text(if is_copied { "Copied!" } else { "Copy Log" })
                        .size(11)
                        .color(if is_copied { c.success } else { c.text_primary }),
                )
                .style(theme::secondary_button_style(dark))
                .padding([4, 10])
                .on_press(Message::CopyJobLog(job.id));

                let toggle_btn = button(
                    text(if expanded {
                        "Hide Output"
                    } else {
                        "Show Output"
                    })
                    .size(11),
                )
                .style(theme::secondary_button_style(dark))
                .padding([4, 10])
                .on_press(Message::ToggleJobExpanded(job.id, !expanded));

                let mut header_row = row![
                    container(
                        text(format!("#{}", job.id))
                            .size(11)
                            .font(Font::MONOSPACE)
                            .color(c.text_muted)
                    )
                    .padding([2, 7])
                    .style(theme::badge_style(c.bg_card_hover)),
                    text(&job.command)
                        .size(13)
                        .font(Font::MONOSPACE)
                        .color(c.text_primary),
                    horizontal_space(),
                    text(if job.truncated_lines > 0 {
                        format!(
                            "{line_count} line{} ({} earlier truncated)",
                            if line_count == 1 { "" } else { "s" },
                            job.truncated_lines
                        )
                    } else {
                        format!(
                            "{line_count} line{}",
                            if line_count == 1 { "" } else { "s" }
                        )
                    })
                    .size(11)
                    .color(c.text_muted),
                    text(&job.started_at).size(11).color(c.text_muted),
                    container(text(status_str).size(11).color(s_fg))
                        .padding([2, 8])
                        .style(theme::badge_style(s_bg)),
                ]
                .spacing(8)
                .align_y(Alignment::Center);

                if job.running {
                    header_row = header_row.push(
                        button(text("Cancel").size(11))
                            .style(button::danger)
                            .padding([4, 10])
                            .on_press(Message::CancelJob(job.id)),
                    );
                }

                header_row = header_row.push(copy_btn).push(toggle_btn);

                let mut card_col = column![
                    header_row,
                    row![
                        container(self.view_progress_bar(job.progress, 6.0))
                            .width(Length::Fill),
                        text(&job.stage).size(11).color(c.text_muted),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                ]
                .spacing(10);

                if expanded {
                    card_col = card_col.push(
                        container(
                            scrollable(
                                text(&job.cached_log)
                                    .size(12)
                                    .font(Font::MONOSPACE)
                                    .color(theme::rgb8(226, 232, 240))
                                    .width(Length::Fill),
                            )
                            .direction(theme::thin_scrollbar())
                            .style(theme::scrollbar_style(dark))
                            .height(Length::Shrink),
                        )
                        .padding(12)
                        .width(Length::Fill)
                        .max_height(260.0)
                        .style(theme::terminal_style(dark)),
                    );
                }

                col = col.push(
                    container(card_col)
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
