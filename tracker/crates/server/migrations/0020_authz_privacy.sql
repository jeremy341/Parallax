ALTER TABLE devices ADD COLUMN unlinked_at TIMESTAMPTZ;

-- Preserve the identity attached to existing audit events before the user foreign keys are nulled.
CREATE FUNCTION audit_deleted_user_names() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    UPDATE audit_log
       SET detail = detail
             || CASE WHEN actor_id = OLD.id THEN jsonb_build_object('actor_username', OLD.username) ELSE '{}'::jsonb END
             || CASE WHEN target_user_id = OLD.id THEN jsonb_build_object('target_username', OLD.username) ELSE '{}'::jsonb END
     WHERE actor_id = OLD.id OR target_user_id = OLD.id;
    RETURN OLD;
END;
$$;

CREATE TRIGGER users_audit_names_before_delete
BEFORE DELETE ON users
FOR EACH ROW EXECUTE FUNCTION audit_deleted_user_names();

-- Older deletion records duplicated reviewer note bodies. Account deletion now purges them instead.
DELETE FROM departed;
