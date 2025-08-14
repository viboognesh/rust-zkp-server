pub mod zkp_auth {
    include!("./zkp_auth.rs");
}

use std::{collections::HashMap, sync::Mutex};

use zkp_server::ZKP;

use num_bigint::BigUint;
use tonic::{Code, Request, Response, Status, transport::Server};

use crate::zkp_auth::{
    AuthenticationAnswerRequest, AuthenticationAnswerResponse, AuthenticationChallengeRequest,
    AuthenticationChallengeResponse, RegisterRequest, RegisterResponse,
    auth_server::{Auth, AuthServer},
};

#[derive(Debug, Default)]
pub struct AuthImpl {
    pub user_info: Mutex<HashMap<String, UserInfo>>,
    pub auth_id_to_user: Mutex<HashMap<String, String>>,
}

#[derive(Debug, Default)]
pub struct UserInfo {
    //registration
    pub user_name: String,
    pub y1: BigUint,
    pub y2: BigUint,
    //authentication
    pub r1: BigUint,
    pub r2: BigUint,
    //verification
    pub c: BigUint,
    pub s: BigUint,
    pub session_id: String,
}

#[tonic::async_trait]
impl Auth for AuthImpl {
    async fn register(
        &self,
        request: Request<RegisterRequest>,
    ) -> Result<Response<RegisterResponse>, Status> {
        let register_request = request.into_inner();
        println!("Processing request {:?}", register_request);
        let RegisterRequest {
            user: username,
            y1,
            y2,
        } = register_request;

        let user_info = UserInfo {
            user_name: username.clone(),
            y1: BigUint::from_bytes_be(&y1),
            y2: BigUint::from_bytes_be(&y2),
            ..Default::default()
        };

        let user_info_hash_map = &mut self.user_info.lock().unwrap();
        user_info_hash_map.insert(username, user_info);

        Ok(Response::new(RegisterResponse {}))
    }

    async fn create_authentication_challenge(
        &self,
        request: Request<AuthenticationChallengeRequest>,
    ) -> Result<Response<AuthenticationChallengeResponse>, Status> {
        let request = request.into_inner();
        println!("Processing Challenge Request {:?}", request);
        let username = request.user;

        let user_info_hashmap = &mut self.user_info.lock().unwrap();

        if let Some(user_info) = user_info_hashmap.get_mut(&username) {
            let (_, _, _, q) = ZKP::get_constants();

            let c = ZKP::generate_random_number_below(&q);
            let auth_id = ZKP::gen_random_string(12);

            user_info.r1 = BigUint::from_bytes_be(&request.r1);
            user_info.r2 = BigUint::from_bytes_be(&request.r2);
            user_info.c = c.clone();

            let auth_id_to_username = &mut self.auth_id_to_user.lock().unwrap();
            auth_id_to_username.insert(auth_id.clone(), username);

            Ok(Response::new(AuthenticationChallengeResponse {
                auth_id,
                c: c.to_bytes_be(),
            }))
        } else {
            return Err(Status::new(
                Code::NotFound,
                format!("User {} not found in database", username),
            ));
        }
    }

    async fn verify_authentication(
        &self,
        request: Request<AuthenticationAnswerRequest>,
    ) -> Result<Response<AuthenticationAnswerResponse>, Status> {
        let request = request.into_inner();

        let auth_id = request.auth_id;
        let auth_id_to_user_hashmap = &mut self.auth_id_to_user.lock().unwrap();

        if let Some(user_name) = auth_id_to_user_hashmap.get(&auth_id) {
            let user_info_hash_map = &mut self.user_info.lock().unwrap();
            let user_info = user_info_hash_map
                .get_mut(user_name)
                .expect("There is no username for the given auth_id");

            let zkp = ZKP::get_defined_zkp();
            let s = BigUint::from_bytes_be(&request.s);
            let verification = zkp.verify(
                &user_info.r1,
                &user_info.r2,
                &user_info.y1,
                &user_info.y2,
                &user_info.c,
                &s,
            );

            if verification {
                let session_id = ZKP::gen_random_string(12);
                return Ok(Response::new(AuthenticationAnswerResponse { session_id }));
            } else {
                return Err(Status::new(
                    Code::PermissionDenied,
                    format!("AuthId {} sent a bad solution to the challenge", auth_id),
                ));
            }
        } else {
            return Err(Status::new(
                Code::NotFound,
                format!("AuthId: {} not found in database", auth_id),
            ));
        }
    }
}

#[tokio::main]
async fn main() {
    let addr = "127.0.0.1:50051".to_string();

    println!("Running the server in {addr}");

    let auth_impl = AuthImpl::default();

    Server::builder()
        .add_service(AuthServer::new(auth_impl))
        .serve(addr.parse().expect("Could not parse address"))
        .await
        .unwrap();
}
