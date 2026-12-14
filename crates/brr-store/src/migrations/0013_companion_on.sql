UPDATE profile SET settings = json_set(settings, '$.companion', json('true'));
UPDATE template SET settings = json_set(settings, '$.companion', json('true'));
