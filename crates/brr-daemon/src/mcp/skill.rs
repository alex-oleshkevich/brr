use rmcp::model::{
    Resource, ResourceContents, Skill, SkillFrontmatter, SkillResource, SkillResources,
};

pub const SKILL_MD: &str = include_str!("../../../../skills/brr/SKILL.md");
pub(super) const SKILL_URI: &str = "skill://brr/SKILL.md";
pub(super) const SKILL_NAME: &str = "brr";
pub(super) const DESCRIPTION_KEY: &str = "description: ";
const MARKDOWN_MIME: &str = "text/markdown";

// Every agent pays for this text in its context; the workflow itself is in the skill.
pub(super) const INSTRUCTIONS: &str = "brr runs real browsers from saved Profiles. \
Start with `profile_launch{profile, url}`, then `snapshot` for element refs. \
Refs go stale: take a new `snapshot` after each change. \
To read or search the web without a Profile, use `web_fetch` and `web_search`. \
Call `instance_stop` when done. \
The full guide is the skill at skill://brr/SKILL.md.";

fn description() -> &'static str {
    SKILL_MD
        .lines()
        .find_map(|line| line.strip_prefix(DESCRIPTION_KEY))
        .unwrap_or_default()
}

pub(super) fn skill() -> Skill {
    Skill::new(
        SKILL_URI,
        SkillFrontmatter::new(SKILL_NAME, description()),
        SkillResources::Files(vec![SkillResource::from_bytes(
            SKILL_URI,
            SKILL_MD.as_bytes(),
        )]),
    )
}

pub(super) fn resource() -> Resource {
    Resource::new(SKILL_URI, SKILL_NAME)
        .with_description(description())
        .with_mime_type(MARKDOWN_MIME)
}

pub(super) fn contents() -> ResourceContents {
    ResourceContents::text(SKILL_MD, SKILL_URI).with_mime_type(MARKDOWN_MIME)
}
