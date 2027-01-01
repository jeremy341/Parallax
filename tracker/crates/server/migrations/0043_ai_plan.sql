-- What the person says they pay a month for AI plans, in US cents. Their own note, shown only to them.
ALTER TABLE users ADD COLUMN ai_plan_month_cents INT CHECK (ai_plan_month_cents BETWEEN 0 AND 10000000);
