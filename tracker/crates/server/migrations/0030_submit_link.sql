-- The submit link: the form a program sends people on to from /submit/{slug}. Empty while the link is off.
ALTER TABLE programs ADD COLUMN form_url TEXT NOT NULL DEFAULT '' CHECK (char_length(form_url) <= 2000);
