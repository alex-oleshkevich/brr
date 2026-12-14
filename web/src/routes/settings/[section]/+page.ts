import { error } from '@sveltejs/kit';
import { settingsSections } from '$lib/settings/sections';

export const load = ({ params }) => {
  const section = settingsSections.find((candidate) => candidate.id === params.section);
  if (!section) error(404, 'There is no such Settings section.');

  return { section };
};
