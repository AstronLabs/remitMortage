export type CommunicationType = "marketing" | "transactional";

export interface CommunicationConsentPreferences {
  marketingOptIn: boolean;
  transactionalOptIn: boolean;
}

const consentStore = new Map<string, CommunicationConsentPreferences>();

function getOrCreatePreferences(userId: string): CommunicationConsentPreferences {
  let prefs = consentStore.get(userId);
  if (!prefs) {
    prefs = { marketingOptIn: false, transactionalOptIn: true };
    consentStore.set(userId, prefs);
  }
  return prefs;
}

export function getCommunicationConsent(userId: string): CommunicationConsentPreferences {
  const prefs = getOrCreatePreferences(userId);
  return { ...prefs };
}

export function setMarketingConsent(userId: string, marketingOptIn: boolean): CommunicationConsentPreferences {
  const prefs = getOrCreatePreferences(userId);
  prefs.marketingOptIn = marketingOptIn;
  return { ...prefs };
}

export function setTransactionalConsent(userId: string, transactionalOptIn: boolean): CommunicationConsentPreferences {
  const prefs = getOrCreatePreferences(userId);
  prefs.transactionalOptIn = transactionalOptIn;
  return { ...prefs };
}

export function canSendCommunication(userId: string, type: CommunicationType): boolean {
  const prefs = getOrCreatePreferences(userId);
  return type === "marketing" ? prefs.marketingOptIn : prefs.transactionalOptIn;
}
